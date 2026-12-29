// Ridge Cloud — 浏览器 controller 端 WebRTC + E2EE provider（契约 §5 信令、§7 E2EE）。
//
// 角色：浏览器 controller 是 **offerer**（契约 §5.1）。它是 `RidgeCloudProvider`
// （桌面 host = answerer）的**镜像**，差异仅在 WebRTC 协商方向与 E2EE 方向：
//   - 信令 role=controller（user JWT，scope=user，§3）；host 用 device JWT、role=host。
//   - **主动创建 DataChannel(label="ridge", ordered) + createOffer/setLocalDescription**，
//     发 offer、收 host 的 answer → setRemoteDescription（host 是被动 answerer）。
//   - E2EE 发出方向为 controller→host(**dir=1**)，收 host→controller(dir=0)；与 host
//     provider 的 dir 严格相反（见 §7.2）。
//
// 连接流程（契约 §5.1）：
//   1. GET /api/v1/ice-servers(Bearer user) 取 iceServers（§5.2，不硬编码 STUN）。
//   2. 连 wss://{hostDevice}-{username}.{BASE_DOMAIN}/ws?token=<userJWT>&role=controller（§1/§3）。
//   3. 收 welcome(peerPresent:true) 或 peer-join（host 已在房）→ controller 创建 offer：
//      createDataChannel("ridge") → createOffer → setLocalDescription → 发 offer。
//   4. 收 host answer → setRemoteDescription；双向 trickle ICE（§5.1）。
//   5. DataChannel open → 跑 §7.1 E2EE 握手（首两条二进制消息：0x01||pub32）。
//   6. 握手完成后，对业务帧加密收发（seal/open）。明文帧 = §7 的 1 字节前缀 mux 帧
//      （由 cloudWebrtcAdapter 处理；本 provider 只做 opaque 加解密）。
//
// ⚠️ 安全现状（GM D-GM-10 / 契约 §5.5）：§7.1 握手只验"首帧是 0x01||pub32"，**不**
// 校验对端临时公钥与配对设备/账户身份的绑定 —— 仅凭信令 relay 把双方撮合到同一
// room 即建会话（relay-trust）。relay 可信时够用；cloud 后端被攻陷理论可 MITM。
// 完整绑定是跨仓库的协议级变更，本期不做（与 host 侧 KeyBindingVerifier 接入点对称）。
//
// WSS relay 兜底（provider 层）：ICE gathering 完成且本地 candidate=0（云浏览器
// 零候选实证形态），或 offer 后 ICE_FALLBACK_MS 内 ICE 未连通时，不进 error 态，
// 自动在**同一条信令 WS** 上 relay-open 切到 WSS relay 单道传输：E2EE 握手照旧
// （首条 relay-data payload + e2ee-pubkey 信令旁路），业务帧仍 seal/open，只是
// wire 从 DataChannel 换成带 seq/窗口/重传/累计 ack 的可靠层。WebRTC 正常路径
// 行为不变。relay 帧不在生成的 SignalMsg SSOT 内（parseSignal 会把未知 tag 剥成
// {t}），故在本文件内自行解析/构造，待 signaling 生成管线纳入 relay tag 后迁移。

import {
  type RemoteConnectionProvider,
  type CloudConnectionState,
  type CloudConnectionCallbacks,
  CHANNEL,
  MAX_PANE_FRAME_BYTES,
  encodeJsonFrame,
  encodePaneLaneProbeFrame,
  isPaneLaneReadyFrame,
  encodeChunks,
  ChunkReassembler,
} from '@ridge/remote';
import { parseSignal, isInboundSignal } from './signaling';
import type { SignalMsg, SignalIn, JsonValue } from './signaling';
import { secureRandomUnit } from '../transport/random';
import {
  E2eeSession,
  DIR_CONTROLLER_TO_HOST,
  generateEphemeralKeyPair,
  encodeHandshakeFrame,
  decodeAnyHandshakeFrame,
  buildIdBindContext,
  verifyIdBindSignature,
  buildBindTranscript,
  deriveSessionKey,
  bytesToBase64,
  base64ToBytes,
  BYE_REASON_SIGNATURE_INVALID,
  type EphemeralKeyPair,
} from './e2ee';
import { checkOrPinDeviceIdentity } from './deviceTrust';
import { decideKeyBinding, type KeyBindingMode } from './keyBinding';
import { getIceServers, type IceServer } from './apiClient';
import { BASE_DOMAIN, cloudWsScheme } from './apiClient';
import { getOrCreateCli } from './controllerInstanceId';
import { backoffMs } from '../reconnectPolicy';
import {
  remotePerfMark,
  remotePerfSamplePeerConnection,
} from '../transport/remotePerfTrace';
import { BUFFERED_HIGH_WATERMARK, BUFFERED_LOW_WATERMARK } from './cloudTransportLimits';
import { PriorityFrameQueue } from './priorityFrameQueue';
import { isPaneOutputFrame } from '../transport/cloudMux';

/** B3：等待信令旁路公钥到达的宽限期（ms）。过期仍未到则回落 relay-trust。 */
const KEY_BIND_GRACE_MS = 3000;

/** DataChannel 标签（契约 §1.1 / §7：label="ridge"）。 */
const DC_LABEL = 'ridge';
/** Optional bulk lane; old hosts ignore it and controller falls back to ridge. */
const DC_PANE_LABEL = 'ridge-pane';

// ── 断线自动重连参数（R17-RECONN：shared reconnectPolicy，parity with Rust）──
/** 'disconnected'（ICE 抖动）自愈宽限（ms）：超时仍未回 connected 才重连。 */
const DISCONNECTED_WATCHDOG_MS = 15_000;
/** ICE restart 后判定未恢复、升级整体重建的期限（ms）。 */
const ICE_RESTART_DEADLINE_MS = 12_000;
/** WebSocket 连接超时（ms）：超时未 open 则判失败重连。 */
const WS_CONNECT_TIMEOUT_MS = 10_000;
/**
 * iter-61：整体接通看门狗（ms）。从 `connect()` 起算，到期仍未 'connected' 即判失败
 * 并给出可操作提示。此前任一环节缺位（host 不在房、host 收不到 offer、answer 丢失、
 * ICE 打不通）都会让 UI **永远**停在「正在连接远程桌面…」——用户实测 rdg 公网远控
 * 即此形态，无任何可诊断信息。宁可报错也不无限转圈。
 */
const CONNECT_WATCHDOG_MS = 30_000;
/**
 * ICE 未连通 → WSS relay 兜底期限（ms），自 offer 发出起算。12s 与既有
 * ICE_RESTART_DEADLINE_MS 同量级：正常 ICE 检查/TURN 分配在此窗内完成，
 * 超窗仍未连通（且 DataChannel 未开）判 ICE 路径不可用，切 relay 而非报错；
 * 代价是极慢网络下本可 12s 后接通的 WebRTC 会降级 relay（E2EE/语义不变）。
 * 零本地 candidate 时不等此期限，gathering 完成即切。
 */
const ICE_FALLBACK_MS = 12_000;
/** WSS relay 可靠层：每方向 seq 从 0、发送窗口（未 ack 帧数上限）。 */
const RELAY_WINDOW = 32;
/** WSS relay 可靠层：未 ack 超此时长重传（同 seq）。 */
const RELAY_RETRANSMIT_MS = 1_000;
/** WSS relay 重传扫描周期（ms）。 */
const RELAY_RETRANSMIT_TICK_MS = 250;
/** relay-open-ack caps 含此值 → 明文裸字节模式（不做 1 字节 mux 前缀）。 */
export const RELAY_TERMINAL_BARE_CAP = 'terminal-bare';

// ── 信令 error 帧分类（契约 §5 错误码 / §5.3 SUPERSEDED）──
/** 终态错误：鉴权/计费/归属类，重连也无用 → 进 'error' 态、停止重连、提示用户。 */
export const TERMINAL_ERROR_CODES: ReadonlySet<string> = new Set([
  'USERNAME_MISMATCH',
  'DEVICE_NOT_OWNED',
  'DEVICE_TOKEN_MISMATCH',
  'DEVICE_PARKED',
  'NOT_PREMIUM',
]);
/** 被自己的新连接顶替：静默关闭、不报错、不重连本连接（换网/刷新预期事件）。 */
export const SUPERSEDED_CODE = 'SUPERSEDED';
/** 可恢复错误（容量/瞬时）：不进终态，onclose 退避重连仍生效，仅上报用户。
 *  注：classification 的 else 分支仍兜底「未知 code」→ 按可恢复处理（前向兼容的安全默认）。 */
export const RECOVERABLE_ERROR_CODES: ReadonlySet<string> = new Set([
  'CONTROLLER_LIMIT_REACHED',
  'TOO_MANY_CONNECTIONS',
]);

// 信令类型来自生成的 SSOT（`./signaling` ← ridge-signaling ts-rs bindings）。入站统一经
// {@link parseSignal} + {@link isInboundSignal} 收窄到 {@link SignalIn}（去掉 kick），出站以
// {@link SignalMsg} 收窄；不再手写副本（漂移由 signaling/conformance+drift 测试钉死）。

export interface ControllerCloudProviderConfig {
  /** user JWT（scope=user），WS 与 ice-servers 鉴权用（§3）。
   *  可传字符串（固定值）或 getter 函数（每次连接/重连时动态取最新 access token，
   *  用于避免长挂机后 token 过期导致 WS 重连失败）。 */
  userToken: string | (() => string);
  /** username（host label 拼接用，契约 §1；host 与 controller 必须同账户）。 */
  username: string;
  /** Base zone，默认 BASE_DOMAIN，集中可改。 */
  baseDomain?: string;
  /**
   * 传输形态变化通知（WebRTC / WSS relay 兜底、mux / terminal-bare 模式、caps）。
   * UI/boot 接线点：收到 mode='terminal-bare' 后，onFrame 明文即终端裸字节、
   * sendFrame 应直接喂终端输入裸字节（不再套 mux 前缀）；mode='mux' 保持既有
   * cloudWebrtcAdapter 语义。relay-open-ack 到达前 caps 为空、mode 暂报 'mux'，
   * ack 后再通知一次终态。provider 不依赖此回调，未传时可用 getTransportInfo() 拉取。
   */
  onTransport?: (info: ControllerTransportInfo) => void;
}

/** 当前 wire 传输：WebRTC DataChannel，或同信令 WS 上的 WSS relay 兜底。 */
export type ControllerTransport = 'webrtc' | 'wss-relay';
/** 明文帧形态：mux=既有 1 字节前缀帧；terminal-bare=终端裸字节（仅 relay caps 协商）。 */
export type ControllerWireMode = 'mux' | 'terminal-bare';

export interface ControllerTransportInfo {
  transport: ControllerTransport;
  mode: ControllerWireMode;
  /** relay-open-ack 返回的 caps（WebRTC 路径为空）。 */
  caps: readonly string[];
  /** 切 relay 的原因（ice-gathering-empty / ice-timeout / connect-watchdog）。 */
  relayFallbackReason?: string;
}

// ── Wire 抽象 ────────────────────────────────────────────────────────────────
// provider 只认 Wire：send(bytes,lane) / onmessage / bufferedAmount / onopen /
// onclose。WebRTC 实现是 ridge + ridge-pane 双 DataChannel；WSS relay 实现是
// 单道可靠层（lane 退化为 ridge/control，pane 帧也走同一道，靠
// PriorityFrameQueue 的优先级与 bufferedAmount 高水位保控制帧延迟）。

type WireLane = 'control' | 'pane';

interface Wire {
  readonly transport: ControllerTransport;
  onmessage: ((bytes: Uint8Array, lane: WireLane) => void) | null;
  onopen: ((lane: WireLane) => void) | null;
  onclose: ((lane: WireLane, reason?: string) => void) | null;
  /** bufferedAmount 回落到低水位（或窗口腾位）时触发，驱动 outbound.resume()。 */
  onbufferedlow: (() => void) | null;
  /** 发送一帧 wire 字节；通道未 open 返回 false（帧被丢弃，与旧 rawSend 语义一致）。 */
  send(bytes: Uint8Array, lane?: WireLane): boolean;
  bufferedAmount(lane?: WireLane): number;
  isOpen(lane?: WireLane): boolean;
  close(): void;
}

class WebRtcWire implements Wire {
  readonly transport = 'webrtc' as const;
  onmessage: Wire['onmessage'] = null;
  onopen: Wire['onopen'] = null;
  onclose: Wire['onclose'] = null;
  onbufferedlow: Wire['onbufferedlow'] = null;

  constructor(
    private readonly dc: RTCDataChannel,
    private readonly paneDc: RTCDataChannel,
  ) {
    this.attach(dc, 'control');
    this.attach(paneDc, 'pane');
  }

  private attach(dc: RTCDataChannel, lane: WireLane): void {
    dc.binaryType = 'arraybuffer';
    dc.bufferedAmountLowThreshold = BUFFERED_LOW_WATERMARK;
    dc.onbufferedamountlow = () => this.onbufferedlow?.();
    dc.onopen = () => this.onopen?.(lane);
    dc.onclose = () => this.onclose?.(lane);
    dc.onmessage = (ev) => {
      const bytes = toBytes(ev.data);
      if (bytes) this.onmessage?.(bytes, lane);
    };
  }

  send(bytes: Uint8Array, lane: WireLane = 'control'): boolean {
    const dc = lane === 'pane' ? this.paneDc : this.dc;
    if (dc.readyState !== 'open') return false;
    // 拷贝出独立 ArrayBuffer，避免发送共享底层 buffer 的视图。
    dc.send(bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) as ArrayBuffer);
    return true;
  }

  bufferedAmount(lane: WireLane = 'control'): number {
    return (lane === 'pane' ? this.paneDc : this.dc).bufferedAmount ?? 0;
  }

  isOpen(lane: WireLane = 'control'): boolean {
    return (lane === 'pane' ? this.paneDc : this.dc).readyState === 'open';
  }

  close(): void {
    for (const dc of [this.dc, this.paneDc]) {
      dc.onopen = dc.onclose = dc.onmessage = null;
      dc.onbufferedamountlow = null;
      try { dc.close(); } catch { /* ignore */ }
    }
  }
}

// ── WSS relay 帧（同信令 WS；不在 SignalMsg SSOT 内，provider 内自解析）──────
// 三仓一致协议：relay-open{v:1,caps} → relay-open-ack{cid,v,caps}；
// relay-data{cid,seq,data:base64(E2EE wire)}；relay-ack{cid,ack}（累计 ack，
// TCP 式口径，与 ridge-next host 一致：ack=下一个期望 seq = 已连续收到的条数；
// 发送端收到 ack 后释放 seq<ack）；relay-close{cid,reason}。
type RelayOutFrame =
  | { t: 'relay-open'; v: 1; caps: Record<string, boolean> }
  | { t: 'relay-data'; cid: string; seq: number; data: string }
  | { t: 'relay-ack'; cid: string; ack: number }
  | { t: 'relay-close'; cid?: string; reason: string };

type RelayInFrame =
  | { t: 'relay-open-ack'; cid: string; v?: number; caps: string[] }
  | { t: 'relay-data'; cid: string; seq: number; data: string }
  | { t: 'relay-ack'; cid: string; ack: number }
  | { t: 'relay-close'; cid?: string; reason?: string };

/** 解析入站 relay 帧；非 relay/字段不合法返回 null（交回既有信令解析/忽略）。 */
function parseRelayFrame(raw: unknown): RelayInFrame | null {
  if (typeof raw !== 'string') return null;
  let obj: unknown;
  try { obj = JSON.parse(raw); } catch { return null; }
  if (typeof obj !== 'object' || obj === null) return null;
  const m = obj as Record<string, unknown>;
  switch (m.t) {
    case 'relay-open-ack':
      if (typeof m.cid !== 'string' || !m.cid) return null;
      return {
        t: 'relay-open-ack', cid: m.cid,
        v: typeof m.v === 'number' ? m.v : undefined,
        // caps 线上形态是 JSON 对象（cloud 校验为对象，数组会被丢弃）：
        // {"terminal-bare":true,"e2ee-v1":true} → 内部归一为启用 cap 名单。
        caps: (typeof m.caps === 'object' && m.caps !== null && !Array.isArray(m.caps))
          ? Object.entries(m.caps as Record<string, unknown>)
              .filter(([, v]) => v === true)
              .map(([k]) => k)
          : [],
      };
    case 'relay-data':
      if (typeof m.cid !== 'string' || typeof m.seq !== 'number' || typeof m.data !== 'string') return null;
      return { t: 'relay-data', cid: m.cid, seq: m.seq, data: m.data };
    case 'relay-ack':
      if (typeof m.cid !== 'string' || typeof m.ack !== 'number') return null;
      return { t: 'relay-ack', cid: m.cid, ack: m.ack };
    case 'relay-close':
      return {
        t: 'relay-close',
        cid: typeof m.cid === 'string' ? m.cid : undefined,
        reason: typeof m.reason === 'string' ? m.reason : undefined,
      };
    default:
      return null;
  }
}

/**
 * WSS relay 单道可靠层：seq 每方向从 0、窗口 32、未 ack 超 1s 重传（同 seq）、
 * 入站去重 + 按序交付 + 累计 ack。bufferedAmount = 未 ack 字节 + 窗口外排队字节，
 * 与 DataChannel bufferedAmount 同口径喂 PriorityFrameQueue 高水位背压。
 */
class WssRelayWire implements Wire {
  readonly transport = 'wss-relay' as const;
  onmessage: Wire['onmessage'] = null;
  onopen: Wire['onopen'] = null;
  onclose: Wire['onclose'] = null;
  onbufferedlow: Wire['onbufferedlow'] = null;

  cid: string | null = null;
  caps: string[] = [];
  readonly stats = { sent: 0, retransmitted: 0, received: 0, deduped: 0, acked: 0 };

  private opened = false;
  private closedFlag = false;
  private nextSeq = 0;
  private readonly unacked = new Map<number, { bytes: Uint8Array; sentAt: number }>();
  private unackedBytes = 0;
  private readonly queue: Uint8Array[] = [];
  private queuedBytes = 0;
  private expectedSeq = 0;
  private readonly reorder = new Map<number, Uint8Array>();
  private tickTimer: ReturnType<typeof setInterval> | null = null;

  constructor(private readonly sendRaw: (frame: RelayOutFrame) => boolean) {}

  /** 发 relay-open（caps 声明支持 terminal-bare；是否启用由 ack caps 决定）。 */
  open(): void {
    this.sendRaw({ t: 'relay-open', v: 1, caps: { [RELAY_TERMINAL_BARE_CAP]: true, 'e2ee-v1': true } });
  }

  handleOpenAck(cid: string, caps: string[]): void {
    if (this.closedFlag || this.opened) return;
    this.cid = cid;
    this.caps = caps;
    this.opened = true;
    this.tickTimer = setInterval(() => this.retransmitTick(), RELAY_RETRANSMIT_TICK_MS);
    this.onopen?.('control');
  }

  handleData(cid: string, seq: number, dataB64: string): void {
    if (this.closedFlag || !this.opened || cid !== this.cid) return;
    if (!Number.isInteger(seq) || seq < 0) return;
    if (seq < this.expectedSeq || this.reorder.has(seq)) {
      this.stats.deduped++;
      this.sendAck(); // 重复帧多半是 ack 丢失，重发累计 ack
      return;
    }
    if (seq >= this.expectedSeq + RELAY_WINDOW) return; // 窗口外：丢弃，等重传对齐
    const bytes = base64ToBytes(dataB64);
    if (!bytes) return;
    this.reorder.set(seq, bytes);
    let next = this.reorder.get(this.expectedSeq);
    while (next) {
      this.reorder.delete(this.expectedSeq);
      this.expectedSeq++;
      this.stats.received++;
      this.onmessage?.(next, 'control');
      next = this.reorder.get(this.expectedSeq);
    }
    this.sendAck();
  }

  handleAck(cid: string, ack: number): void {
    if (this.closedFlag || cid !== this.cid) return;
    for (const [seq, entry] of this.unacked) {
      // ack=下一个期望 seq：只释放 seq<ack（seq===ack 尚未被对端收到）。
      if (seq < ack) {
        this.unacked.delete(seq);
        this.unackedBytes -= entry.bytes.byteLength;
        this.stats.acked++;
      }
    }
    this.pumpQueue();
    if (this.bufferedAmount() < BUFFERED_LOW_WATERMARK) this.onbufferedlow?.();
  }

  handleClose(reason?: string): void {
    if (this.closedFlag) return;
    this.closedFlag = true;
    this.stopTick();
    this.onclose?.('control', reason);
  }

  send(bytes: Uint8Array): boolean {
    if (!this.opened || this.closedFlag || !this.cid) return false;
    const copy = bytes.slice();
    if (this.unacked.size >= RELAY_WINDOW) {
      this.queue.push(copy);
      this.queuedBytes += copy.byteLength;
      return true;
    }
    this.transmit(this.nextSeq++, copy);
    return true;
  }

  bufferedAmount(): number {
    return this.unackedBytes + this.queuedBytes;
  }

  isOpen(): boolean {
    return this.opened && !this.closedFlag;
  }

  /** 本端主动关闭：尽力发 relay-close，不触发 onclose（与 DataChannel close 语义一致）。 */
  close(): void {
    if (this.closedFlag) return;
    this.closedFlag = true;
    this.stopTick();
    if (this.cid) this.sendRaw({ t: 'relay-close', cid: this.cid, reason: 'client-close' });
  }

  private transmit(seq: number, bytes: Uint8Array): void {
    this.unacked.set(seq, { bytes, sentAt: Date.now() });
    this.unackedBytes += bytes.byteLength;
    this.stats.sent++;
    this.sendRaw({ t: 'relay-data', cid: this.cid!, seq, data: bytesToBase64(bytes) });
  }

  private pumpQueue(): void {
    while (this.queue.length > 0 && this.unacked.size < RELAY_WINDOW) {
      const bytes = this.queue.shift()!;
      this.queuedBytes -= bytes.byteLength;
      this.transmit(this.nextSeq++, bytes);
    }
  }

  private retransmitTick(): void {
    if (this.closedFlag || !this.cid) return;
    const now = Date.now();
    for (const [seq, entry] of this.unacked) {
      if (now - entry.sentAt >= RELAY_RETRANSMIT_MS) {
        entry.sentAt = now;
        this.stats.retransmitted++;
        this.sendRaw({ t: 'relay-data', cid: this.cid, seq, data: bytesToBase64(entry.bytes) });
      }
    }
  }

  private sendAck(): void {
    if (!this.cid) return;
    // ack=expectedSeq（下一个期望 seq）；为 0 表示尚未连续收到任何帧
    // （乱序首帧到达时也回 ack=0，明确告知对端缺口在 seq0）。
    this.sendRaw({ t: 'relay-ack', cid: this.cid, ack: this.expectedSeq });
  }

  private stopTick(): void {
    if (this.tickTimer) { clearInterval(this.tickTimer); this.tickTimer = null; }
  }
}

/**
 * 浏览器 controller 端云端连接 provider（offerer）。
 *
 * 单连接对象；一次 connect(hostDevice) 对应一个 host 会话。disconnect 幂等清理。
 * `connect(deviceId)` 的 deviceId = **目标 host 的 device_name**（房间 label 的
 * device 段）。
 */
export class ControllerCloudProvider implements RemoteConnectionProvider {
  private readonly config: Required<Omit<ControllerCloudProviderConfig, 'onTransport'>> & Pick<ControllerCloudProviderConfig, 'onTransport'>;
  private readonly cb: CloudConnectionCallbacks;

  /** 每次需要 user JWT 时调用：支持固定字符串和动态 getter 两种配置形式。 */
  private _token(): string {
    const t = this.config.userToken;
    return typeof t === 'function' ? t() : t;
  }

  private ws: WebSocket | null = null;
  private pc: RTCPeerConnection | null = null;
  /** 当前 wire（WebRTC 双道或 WSS relay 单道）；provider 其余逻辑只认 Wire。 */
  private wire: Wire | null = null;
  private transport: ControllerTransport = 'webrtc';
  private wireMode: ControllerWireMode = 'mux';
  private relayCaps: string[] = [];
  private relayFallbackReason: string | undefined;
  /** S1 遥测同口径：relay 兜底触发计数（进程内，人工读数）。 */
  readonly relayCounters = { fallbacks: 0 };

  private ephemeral: EphemeralKeyPair | null = null;
  private session: E2eeSession | null = null;
  private paneSession: E2eeSession | null = null;
  /** True only after the host explicitly confirms its pane lane is wired. */
  private paneLaneReady = false;
  private paneLaneProbeSent = false;
  /** Keep future control/input ahead of queued pane frames before sealing. */
  private readonly outbound = new PriorityFrameQueue({
    send: (frame) => this.sealAndSend(frame),
    canSendPane: () => {
      // relay 单道：bufferedAmount=未 ack+排队字节，同高水位映射背压。
      const lane = this.transport === 'webrtc' && this.paneLaneReady ? 'pane' : 'control';
      return (this.wire?.bufferedAmount(lane) ?? 0) < BUFFERED_HIGH_WATERMARK;
    },
    onPaneDrop: () =>
      remotePerfMark('transport-send', {
        transport: this.transport === 'wss-relay' ? 'wss-relay-pane-drop' : 'cloud-webrtc-pane-drop',
        queueBytes: this.wire?.bufferedAmount(
          this.transport === 'webrtc' && this.paneLaneReady ? 'pane' : 'control',
        ) ?? 0,
      }),
  });
  private handshakeDone = false;
  /** offer 是否已发起（防 welcome+peer-join 双触发重复 createOffer）。 */
  private offerStarted = false;
  // ── 传输层分片（修 RTCDataChannel max-message-size，见 cloudChunk.ts）──
  /** 发送帧计数器（每帧一个 msgId，供接收端重组）。 */
  private sendMsgId = 0;
  /** Pane bulk lane has an independent chunk id space and E2EE counter. */
  private paneSendMsgId = 0;
  /** 入站分片重组器（按序拼回完整密文再 open）。 */
  private readonly reassembler = new ChunkReassembler();
  private readonly paneReassembler = new ChunkReassembler();

  private state: CloudConnectionState = 'disconnected';
  private closed = false;
  private hostDevice = '';

  // ── 断线自动重连状态（弱网 P1；口径与 LAN RemoteConnection 对齐）──
  /** 首连缓存的 ICE servers，供重连重建复用（弱网下不再发 API）。 */
  private iceServers: IceServer[] = [];
  private reconnectTimer: ReturnType<typeof setTimeout> | null = null;
  private reconnectAttempts = 0;
  /** 'disconnected'（ICE 抖动）自愈看门狗。 */
  private disconnectedTimer: ReturnType<typeof setTimeout> | null = null;
  /** ICE restart 升级看门狗（限期未恢复 → 整体重建）。 */
  private iceRestartTimer: ReturnType<typeof setTimeout> | null = null;
  /** 本次断线是否已尝试过 ICE restart（避免对同一次断线反复 restart 死循环）。 */
  private iceRestartTried = false;
  /** iter-61 接通看门狗计时器（限期未 connected → 可读错误，取代无限 spinner）。 */
  private connectWatchdog: ReturnType<typeof setTimeout> | null = null;
  /** offer 后 ICE 未连通 → relay 兜底计时器。 */
  private iceFallbackTimer: ReturnType<typeof setTimeout> | null = null;
  /** host 是否在房（welcome.peerPresent / peer-join / peer-leave 维护），供超时诊断分级。 */
  private hostPresent = false;
  private pendingRemoteIce: RTCIceCandidateInit[] = [];
  private answerReceived = false;
  private remoteDescriptionReady = false;
  private localIceCount = 0;
  private remoteIceCount = 0;
  private rejectedIceCount = 0;

  // ── B3（D-GM-10）E2EE 公钥↔身份绑定状态 ──
  /** host 经已认证信令旁路转发回来的临时公钥；尚未到达为 null。 */
  private peerSigKey: Uint8Array | null = null;
  /** DataChannel 握手解出的 host 公钥，待与信令公钥比对。 */
  private pendingHandshakePub: Uint8Array | null = null;
  private bindTimer: ReturnType<typeof setTimeout> | null = null;
  private bindingDecided = false;
  private bindingAccepted = false;
  private bindingMode: KeyBindingMode = 'pending';
  /** S1 遥测第一阶段（F2）：绑定终态进程内计数（enforced vs 宽限回落 relay-trust），人工读数。 */
  /** S1 遥测（F2+F3）：B3 绑定路径计数 + TOFU 指纹变化计数（进程内，人工读数）。 */
  readonly bindingCounters = { enforced: 0, relayTrust: 0, tofuChanged: 0 };
  /** 零信任 #1：收到 host 0x02 后存的信道绑定 transcript（供 totp-bind）；旧 host 为 null。 */
  private bindTranscript: Uint8Array | null = null;

  constructor(config: ControllerCloudProviderConfig, callbacks: CloudConnectionCallbacks = {}) {
    this.config = {
      userToken: config.userToken,
      username: config.username,
      baseDomain: config.baseDomain ?? BASE_DOMAIN,
      onTransport: config.onTransport,
    };
    this.cb = callbacks;
  }

  getState(): CloudConnectionState {
    return this.state;
  }

  /** 当前传输形态（transport/mode/caps）；boot/UI 接线与诊断拉取点。 */
  getTransportInfo(): ControllerTransportInfo {
    return {
      transport: this.transport,
      mode: this.wireMode,
      caps: [...this.relayCaps],
      relayFallbackReason: this.relayFallbackReason,
    };
  }

  /** relay-open-ack caps（WebRTC 路径为空数组）。 */
  getCaps(): readonly string[] {
    return [...this.relayCaps];
  }

  private notifyTransport(): void {
    this.config.onTransport?.(this.getTransportInfo());
  }

  private setState(s: CloudConnectionState): void {
    if (this.state === s) return;
    this.state = s;
    // iter-61：接通即撤看门狗；离开 connected（重连中）则重新起表，保证任何一次
    // 「连不上」都在限期内变成可读错误而不是无限 spinner。
    if (s === 'connected') this.clearConnectWatchdog();
    this.cb.onState?.(s);
  }

  /** iter-61 接通看门狗：限期内未 'connected' → 报可操作错误（附最后已知阶段）。 */
  private armConnectWatchdog(): void {
    this.clearConnectWatchdog();
    this.connectWatchdog = setTimeout(() => {
      this.connectWatchdog = null;
      if (this.closed || this.state === 'connected' || this.state === 'error') return;
      // 看门狗判定 ICE 未连通（host 在房、已发 offer、通道未开）→ 先 relay 兜底，
      // 不进 error 态；relay 腿由 startRelayFallback 重起看门狗单独限期。
      if (this.transport === 'webrtc' && this.state === 'connecting' && this.startRelayFallback('connect-watchdog')) {
        return;
      }
      let stage: string;
      if (this.transport === 'wss-relay') {
        stage = this.wire?.isOpen()
          ? 'WSS relay 已接通但加密握手未完成（transport=wss-relay）'
          : `WSS relay 未收到 relay-open-ack（transport=wss-relay，ICE 发送 ${this.localIceCount}、收到 ${this.remoteIceCount}）`;
      }
      else if (!this.hostPresent) stage = '远程主机未上线（host 未连接到中继）';
      else if (!this.offerStarted) stage = '尚未发起连接协商';
      else if (this.state === 'handshaking') stage = '加密握手未完成';
      else if (!this.answerReceived) stage = '未收到主机 answer（请检查主机协商与中继转发）';
      else if (!this.remoteDescriptionReady) stage = '主机 answer 尚未完成应用';
      else if (this.pc?.iceConnectionState === 'connected' || this.pc?.iceConnectionState === 'completed') {
        stage = 'ICE 已接通，数据通道尚未打开';
      } else {
        const turn = this.iceServers.some((s) => [s.urls].flat().some((url) => /^turns?:/.test(url)));
        stage = `ICE 候选未连通（发送 ${this.localIceCount}、收到 ${this.remoteIceCount}、拒绝 ${this.rejectedIceCount}；TURN ${turn ? '已配置' : '未配置'}）`;
      }
      this.fail(
        `连接远程桌面超时：${stage}。请确认目标主机上 Ridge / rdg remote 正在运行，然后重试。`,
        'HOST_UNREACHABLE',
      );
    }, CONNECT_WATCHDOG_MS);
  }

  private clearConnectWatchdog(): void {
    if (this.connectWatchdog) {
      clearTimeout(this.connectWatchdog);
      this.connectWatchdog = null;
    }
  }

  private fail(message: string, code?: string): void {
    this.cb.onError?.(message, code);
    this.setState('error');
  }

  /** 房间 label：{hostDevice}-{username}（契约 §1.1）。 */
  private roomLabel(hostDevice: string): string {
    return `${hostDevice}-${this.config.username}`;
  }

  async connect(deviceId: string): Promise<void> {
    if (this.state === 'connecting' || this.state === 'handshaking' || this.state === 'connected') {
      return; // 已在连接中，幂等
    }
    this.closed = false;
    this.reconnectAttempts = 0;
    this.offerStarted = false;
    this.hostDevice = deviceId;
    this.hostPresent = false;
    this.transport = 'webrtc';
    this.wireMode = 'mux';
    this.relayCaps = [];
    this.relayFallbackReason = undefined;
    this.resetBinding();
    this.setState('connecting');
    this.armConnectWatchdog();

    // §diagnostic: 记录连接开始（不打 username/token 等凭据，避免泄漏到浏览器 console）
    console.log('[cloud-controller] connecting', {
      deviceId,
      baseDomain: this.config.baseDomain,
    });

    // 1. 取 ICE servers（契约 §5.2：必须调接口，不硬编码 STUN）。
    let iceServers: IceServer[];
    try {
      const res = await getIceServers(this._token());
      iceServers = res.iceServers ?? [];
      // §diagnostic: 记录 ICE 服务器获取结果
      console.log('[cloud-controller] ice servers fetched', {
        count: iceServers.length,
        urls: iceServers.flatMap((s) => s.urls),
      });
    } catch (e: unknown) {
      console.error('[cloud-controller] failed to fetch ICE servers', e);
      this.fail(e instanceof Error ? e.message : '获取 ICE 服务器失败', 'NETWORK');
      return;
    }
    if (this.closed) return;

    this.iceServers = iceServers; // 缓存供重连重建复用（STUN/TURN 稳定，弱网下不再发 API）。
    this.setupPeerConnection(iceServers);
    this.openSignaling(deviceId);
  }

  private setupPeerConnection(iceServers: IceServer[]): void {
    this.resetIceNegotiation();
    const pc = new RTCPeerConnection({ iceServers: iceServers as RTCIceServer[] });
    this.pc = pc;

    // 本端 ICE candidate → 经信令转发给对端（§5.1 trickle）。
    pc.onicecandidate = (ev) => {
      if (this.pc !== pc || this.closed) return;
      if (ev.candidate) this.localIceCount++;
      // toJSON() 是 RTCIceCandidateInit；线类型是 JsonValue（serde_json），边界处收窄。
      this.sendSignal({
        t: 'ice',
        candidate: ev.candidate ? (ev.candidate.toJSON() as unknown as JsonValue) : null,
      });
      // gathering 完成（candidate=null）且本地零候选：ICE 无路可走，立即 relay 兜底。
      if (!ev.candidate && this.localIceCount === 0) {
        this.startRelayFallback('ice-gathering-empty');
      }
    };
    pc.onicegatheringstatechange = () => {
      if (this.pc !== pc || this.closed) return;
      if (pc.iceGatheringState === 'complete' && this.localIceCount === 0) {
        this.startRelayFallback('ice-gathering-empty');
      }
    };

    pc.onconnectionstatechange = () => {
      if (this.pc !== pc || this.closed || this.transport === 'wss-relay') return;
      const cs = pc.connectionState;
      if (cs === 'connected') {
        void remotePerfSamplePeerConnection(pc);
        // 连接恢复：重置退避 + 清看门狗。ICE restart 恢复时 E2EE 会话存活、无需重握手，
        // 直接恢复业务态（驱动 L2 'connected' 边沿 → 重订阅 pane / 重发 $/hello）。
        this.reconnectAttempts = 0;
        this.iceRestartTried = false;
        this.clearDisconnectedWatchdog();
        this.clearIceRestartDeadline();
        if (this.handshakeDone && this.bindingAccepted) this.setState('connected');
      } else if (cs === 'failed' || cs === 'closed') {
        if (!this.closed) this.scheduleReconnect('WebRTC 连接中断');
      } else if (cs === 'disconnected') {
        // 短暂抖动可能自愈；起看门狗，超时仍未回 connected 才重连。
        this.armDisconnectedWatchdog();
      }
    };

    // controller 是 offerer：**主动创建** DataChannel（host 端 ondatachannel 被动接收）。
    const dc = pc.createDataChannel(DC_LABEL, { ordered: true });
    // Keep control/input isolated from PTY bulk when the peer supports the
    // optional lane. Legacy hosts simply ignore this channel and continue on
    // the authenticated `ridge` channel.
    const paneDc = pc.createDataChannel(DC_PANE_LABEL, { ordered: true });
    const wire = new WebRtcWire(dc, paneDc);
    this.wire = wire;
    this.attachWire(wire);
  }

  /** 把 provider 回调挂到当前 wire（WebRTC / relay 共用同一套入站与握手逻辑）。 */
  private attachWire(wire: Wire): void {
    wire.onbufferedlow = () => this.outbound.resume();
    wire.onopen = (lane) => {
      if (this.wire !== wire || this.closed || lane !== 'control') return;
      this.clearIceFallbackTimer();
      this.setState('handshaking');
      this.startE2eeHandshake();
    };
    wire.onclose = (lane, reason) => this.handleWireClose(wire, lane, reason);
    wire.onmessage = (bytes, lane) => {
      if (this.wire !== wire || this.closed) return;
      this.onWireMessage(bytes, lane);
    };
  }

  private handleWireClose(wire: Wire, lane: WireLane, reason?: string): void {
    if (this.wire !== wire || this.closed) return;
    if (lane === 'pane') {
      this.paneLaneReady = false;
      return;
    }
    if (wire.transport === 'wss-relay') {
      // 未授权是终态：重连只会重复被拒，进 error 态并拆传输（不排重连）。
      if (reason && /unauthorized|forbidden|not[-_ ]?premium/i.test(reason)) {
        this.fail(`WSS relay 未授权（${reason}），已断开`, 'FORBIDDEN');
        this.teardownTransport();
        return;
      }
      this.scheduleReconnect(`WSS relay 已关闭${reason ? `（${reason}）` : ''}`);
      return;
    }
    this.scheduleReconnect('数据通道已关闭');
  }

  /** 发起 E2EE 握手：本端生成临时密钥对并发送 0x01||pub32（契约 §7.1）。 */
  private startE2eeHandshake(): void {
    this.ephemeral = generateEphemeralKeyPair();
    this.handshakeDone = false;
    this.session = null;
    this.paneSession = null;
    this.paneLaneReady = false;
    this.paneLaneProbeSent = false;
    this.sendMsgId = 0;
    this.paneSendMsgId = 0;
    this.outbound.clear();
    this.reassembler.reset(); // 新会话：清掉上一会话遗留的在途分片
    this.paneReassembler.reset();
    this.rawSend(encodeHandshakeFrame(this.ephemeral.publicKey));
    // B3：把本端临时公钥经**已认证信令**旁路上报，供 host 比对 DataChannel 握手公钥
    // （走与 DataChannel 不同的 TLS 信令通道，网络 MITM 无法同时篡改两者）。
    this.sendSignal({ t: 'e2ee-pubkey', pubkey: bytesToBase64(this.ephemeral.publicKey) });
  }

  private onWireMessage(bytes: Uint8Array, lane: WireLane = 'control'): void {
    remotePerfMark('raw-receive', {
      bytes: bytes.byteLength,
      transport: this.transport === 'wss-relay' ? 'wss-relay' : 'cloud-webrtc-wire',
      queueBytes: this.wire?.bufferedAmount(lane) ?? 0,
    });
    if (this.pc && this.transport === 'webrtc') {
      void remotePerfSamplePeerConnection(this.pc);
    }
    if (!this.handshakeDone) {
      if (lane === 'control') this.handleHandshake(bytes);
      return;
    }
    this.handleEncryptedFrame(bytes, lane);
  }

  private handleHandshake(bytes: Uint8Array): void {
    try {
      const hs = decodeAnyHandshakeFrame(bytes);
      if (!this.ephemeral) throw new Error('本端临时密钥缺失');
      const myPub = this.ephemeral.publicKey;
      const key = deriveSessionKey(this.ephemeral.privateKey, myPub, hs.ephPub);
      this.session = new E2eeSession(key, DIR_CONTROLLER_TO_HOST);
      this.paneSession = new E2eeSession(key, DIR_CONTROLLER_TO_HOST);
      this.handshakeDone = true;
      this.ephemeral = null;
      if (hs.kind === 'signed') {
        this.resolveSignedBinding(hs.ephPub, myPub, hs.idPub, hs.sig);
      } else {
        this.resolveBindingFromHandshake(hs.ephPub);
      }
    } catch (error) {
      this.fail(error instanceof Error ? error.message : 'E2EE 握手失败，已断开', 'FORBIDDEN');
      this.disconnect();
    }
  }

  private handleEncryptedFrame(bytes: Uint8Array, lane: 'control' | 'pane'): void {
    const session = lane === 'pane' ? this.paneSession : this.session;
    const reassembler = lane === 'pane' ? this.paneReassembler : this.reassembler;
    if (!session) return;
    const ciphertext = reassembler.push(bytes);
    if (!ciphertext) return;
    try {
      const plaintext = session.open(ciphertext);
      if (plaintext.length > MAX_PANE_FRAME_BYTES) return;
      if (lane === 'control' && this.transport === 'webrtc' && isPaneLaneReadyFrame(plaintext)) {
        if (this.wire?.isOpen('pane')) this.paneLaneReady = true;
        this.outbound.resume();
        return;
      }
      if (!this.bindingAccepted) return;
      // Controllers originate input as RPC, so terminal output must also
      // trigger bulk-lane negotiation without waiting for a raw-byte send.
      if (this.wireMode === 'mux' && plaintext[0] === CHANNEL.TERMINAL) this.sendPaneLaneProbe();
      this.cb.onFrame?.(plaintext);
    } catch (error) {
      this.cb.onError?.(
        error instanceof Error ? error.message : '收到无法解密的帧（已丢弃）',
        'FORBIDDEN',
      );
    }
  }


  private resolveSignedBinding(
    hostEphPub: Uint8Array,
    controllerEphPub: Uint8Array,
    hostIdPub: Uint8Array,
    sig: Uint8Array,
  ): void {
    if (this.bindingDecided || this.closed) return;
    const context = buildIdBindContext(
      hostEphPub,
      controllerEphPub,
      this.hostDevice,
      this.config.username,
    );
    if (!verifyIdBindSignature(hostIdPub, context, sig)) {
      this.bindingDecided = true;
      // 概念 6：经 E2EE 0x11 业务通道（**不经 relay**）发 $/bye{signature-invalid} 优雅收尾
      //（D9 语义，与 host 端 keyBinding reject→$/bye→teardown 一致），再断开。
      this.sendByeSignatureInvalid();
      this.fail('E2EE 设备身份签名验证失败（疑似 MITM），已断开', 'FORBIDDEN');
      this.disconnect();
      return;
    }
    // TOFU 固定（host 标识 = {device}-{username}）。指纹变化本期仅告警（P3 翻闸再强拒）。
    const tofu = checkOrPinDeviceIdentity(this.roomLabel(this.hostDevice), hostIdPub);
    if (tofu.status === 'changed') {
      this.bindingCounters.tofuChanged += 1; // S1-F3：warn-only 回落面计数
      this.cb.onError?.(
        `host 设备指纹变化（原 ${tofu.pinned} → 现 ${tofu.actual}），疑似 MITM 或换机`,
        'FORBIDDEN',
      );
    }
    // 零信任 #1：存信道绑定 transcript，供 controller 发 totp-bind（替代明文 totp-verify）。
    this.bindTranscript = buildBindTranscript(hostEphPub, controllerEphPub);
    this.bindingDecided = true;
    this.bindingMode = 'enforced';
    this.bindingCounters.enforced += 1;
    this.bindingAccepted = true;
    this.reconnectAttempts = 0; // 全量握手成功：重置退避曲线
    this.setState('connected');
  }

  // ── B3（D-GM-10）公钥绑定判定 ──────────────────────────────────────────────
  /** DataChannel 握手解出对端公钥后进入判定（信令公钥可能先到/后到）。 */
  private resolveBindingFromHandshake(peerPub: Uint8Array): void {
    this.pendingHandshakePub = peerPub;
    this.decideBinding();
  }

  /**
   * 据「握手公钥 + 信令公钥(可能未到) + 宽限期」三态判定（见 keyBinding.decideKeyBinding）：
   * accept → 标记 connected；reject → 判 MITM 断开；wait → 起宽限计时等信令公钥。
   */
  private decideBinding(graceExpired = false): void {
    if (this.bindingDecided || this.closed || this.pendingHandshakePub == null) return;
    const decision = decideKeyBinding(this.pendingHandshakePub, this.peerSigKey, graceExpired);
    if (decision === 'wait') {
      this.armBindGrace();
      return;
    }
    this.bindingDecided = true;
    if (this.bindTimer) {
      clearTimeout(this.bindTimer);
      this.bindTimer = null;
    }
    if (decision === 'accept') {
      this.bindingMode = this.peerSigKey ? 'enforced' : 'relay-trust';
      if (this.bindingMode === 'enforced') this.bindingCounters.enforced += 1;
      else this.bindingCounters.relayTrust += 1;
      this.bindingAccepted = true;
      this.reconnectAttempts = 0; // 全量握手成功：重置退避曲线
      this.setState('connected');
    } else {
      // reject：握手公钥 ≠ 信令旁路公钥 → 检测到 MITM。
      this.fail('E2EE 公钥绑定校验失败（疑似 MITM），已断开', 'FORBIDDEN');
      this.disconnect();
    }
  }

  /** 信令公钥未到时起一次性宽限计时；到期回落 relay-trust（兼容旧端）。 */
  private armBindGrace(): void {
    if (this.bindTimer || this.bindingDecided) return;
    this.bindTimer = setTimeout(() => {
      this.bindTimer = null;
      this.decideBinding(true);
    }, KEY_BIND_GRACE_MS);
  }

  /** 重置绑定状态（connect/disconnect）。 */
  private resetBinding(): void {
    if (this.bindTimer) {
      clearTimeout(this.bindTimer);
      this.bindTimer = null;
    }
    this.peerSigKey = null;
    this.pendingHandshakePub = null;
    this.bindingDecided = false;
    this.bindingAccepted = false;
    this.bindingMode = 'pending';
    this.bindTranscript = null;
  }

  /** B3 绑定模式（诊断/测试可读）：enforced=已比对一致；relay-trust=回落；pending=未决。 */
  getKeyBindingMode(): KeyBindingMode {
    return this.bindingMode;
  }

  /** 零信任 #1：信道绑定 transcript（仅收到 host 0x02 后可用；旧 host/未握手为 null）。 */
  getBindTranscript(): Uint8Array | null {
    return this.bindTranscript;
  }

  sendFrame(plaintext: Uint8Array): void {
    if (this.state !== 'connected' || !this.session) return;
    // terminal-bare：明文即终端裸字节，不做 mux 分类/优先级队列，直接 seal 发出
    // （背压由 relay 窗口 + bufferedAmount 承担；上层按裸字节语义喂入）。
    if (this.wireMode === 'terminal-bare') {
      this.sealAndSend(plaintext);
      return;
    }
    if (isPaneOutputFrame(plaintext)) this.sendPaneLaneProbe();
    this.outbound.enqueue(plaintext);
  }

  private sealAndSend(plaintext: Uint8Array): void {
    if (this.state !== 'connected') return;
    const wantsPane = this.wireMode === 'mux' && isPaneOutputFrame(plaintext);
    // relay 单道不协商 pane：lane 退化 control，pane 帧与控制帧同道按优先级出队。
    const usePane =
      wantsPane && this.transport === 'webrtc' && this.paneLaneReady &&
      this.paneSession !== null && !!this.wire?.isOpen('pane');
    const session = usePane ? this.paneSession : this.session;
    const lane: WireLane = usePane ? 'pane' : 'control';
    if (!session || !this.wire?.isOpen(lane)) return;
    try {
      this.sendSealed(session.seal(plaintext), lane);
    } catch (e: unknown) {
      // counter 接近上限等 → 触发重建。
      this.fail(e instanceof Error ? e.message : '加密发送失败', 'INTERNAL');
    }
  }

  /** Probe only after the authenticated control lane is connected. */
  private sendPaneLaneProbe(): void {
    if (this.paneLaneProbeSent || this.transport !== 'webrtc' || !this.wire?.isOpen('pane') || this.state !== 'connected') return;
    this.paneLaneProbeSent = true;
    this.sendFrame(encodePaneLaneProbeFrame());
  }

  /**
   * 把一帧已 seal 的密文经传输层分片后发出（修 RTCDataChannel max-message-size）。
   * 每帧一个 msgId；密文 ≤ 单条上限走单条 SINGLE，否则切成多条 ≤16KiB 的 CHUNK。
   */
  private sendSealed(ciphertext: Uint8Array, lane: WireLane = 'control'): void {
    const msgId = lane === 'pane' ? this.paneSendMsgId++ : this.sendMsgId++;
    for (const wire of encodeChunks(ciphertext, msgId)) this.rawSend(wire, lane);
  }

  /** 唯一 wire 发送点：WebRTC 走 DataChannel，relay 走可靠层（seq/窗口/重传）。 */
  private rawSend(bytes: Uint8Array, lane: WireLane = 'control'): void {
    if (!this.wire?.isOpen(lane)) return;
    remotePerfMark('transport-send', {
      bytes: bytes.byteLength,
      transport: this.transport === 'wss-relay' ? 'wss-relay' : 'cloud-webrtc-wire',
      queueBytes: this.wire.bufferedAmount(lane),
    });
    this.wire.send(bytes, lane);
  }

  /**
   * 概念 6：设备签名验证失败时经 **E2EE 0x11 业务通道**（**不经 relay**）发
   * `$/bye{reason:"signature-invalid"}`，让对端（host）拿到结构化收尾原因（D9 语义）。
   * best-effort：会话已派生且 dc 仍 open 才发；发不出静默忽略（disconnect 仍会拆 DataChannel）。
   * 即使会话被 relay-MITM，该帧也只透露"已识破"，不泄露任何机密。
   */
  private sendByeSignatureInvalid(): void {
    if (!this.session || !this.wire?.isOpen('control')) return;
    try {
      const bye = encodeJsonFrame({
        jsonrpc: '2.0',
        method: '$/bye',
        params: { reason: BYE_REASON_SIGNATURE_INVALID },
      });
      this.sendSealed(this.session.seal(bye));
    } catch {
      /* best-effort：seal/发送失败就算了，由 disconnect 收尾 */
    }
  }

  // ─── 信令 WS（契约 §3：WS 用 query ?token=&role=）──────────────────────────

  private openSignaling(hostDevice: string): void {
    const label = this.roomLabel(hostDevice);
    const url =
      `${cloudWsScheme(this.config.baseDomain)}://${label}.${this.config.baseDomain}/ws` +
      `?token=${encodeURIComponent(this._token())}&role=controller` +
      `&cli=${encodeURIComponent(getOrCreateCli())}`;

    // §diagnostic: 记录信令连接信息便于调试（不打 username/token 预览，避免凭据泄漏到 console）
    console.log('[cloud-signaling] connecting', {
      hostDevice,
      baseDomain: this.config.baseDomain,
      url: url.replace(/token=[^&]+/, 'token=<redacted>'),
    });

    let ws: WebSocket;
    try {
      ws = new WebSocket(url);
    } catch (e: unknown) {
      console.error('[cloud-signaling] WebSocket constructor failed', e);
      this.fail(e instanceof Error ? e.message : '信令连接失败', 'NETWORK');
      return;
    }
    this.ws = ws;

    ws.onmessage = (ev) => {
      if (this.ws !== ws || this.closed) return;
      void this.onSignal(ev.data);
    };
    ws.onerror = (ev) => {
      // §diagnostic: 记录 WebSocket 错误详情
      console.error('[cloud-signaling] WebSocket error', { event: ev, readyState: ws.readyState });
      // 仅上报；真正的断开与重连由 onclose 驱动（避免误置 error 终态）。
      if (!this.closed) this.cb.onError?.('信令 WebSocket 错误', 'NETWORK');
    };
    // 蜂窝弱网兜底：WS 连接超时（DNS/代理/防火墙慢→卡死遮挡）→ 触发退避重连。
    const wsConnectTimer = setTimeout(() => {
      if (ws.readyState !== WebSocket.OPEN && !this.closed) {
        console.warn('[cloud-signaling] connection timeout', { readyState: ws.readyState });
        ws.close();
      }
    }, WS_CONNECT_TIMEOUT_MS);
    ws.onopen = () => {
      clearTimeout(wsConnectTimer);
      console.log('[cloud-signaling] connected', { label });
    };
    ws.onclose = (ev) => {
      clearTimeout(wsConnectTimer);
      console.log('[cloud-signaling] closed', { code: ev.code, reason: ev.reason, wasClean: ev.wasClean });
      if (this.closed) return;
      // WSS relay 兜底时信令 WS 本身就是数据通道：断开即传输中断，退避重连整体重建
      //（重建先试 WebRTC，仍不通再自动 relay）。
      if (this.transport === 'wss-relay') {
        this.scheduleReconnect(`WSS relay 信令连接已关闭 (code=${ev.code})`);
        return;
      }
      // RTC 已连通：信令断开无害，且重开信令会在 relay 拿到新 cid → host 视作新 controller
      //（幽灵会话），故不主动重连信令；待 RTC 真断时再整体重建。
      if (this.pc?.connectionState === 'connected') return;
      // 尚未连通 / RTC 也不健康 → 退避重连（整体重建会重开信令）。
      this.scheduleReconnect(`信令连接已关闭 (code=${ev.code})`);
    };
  }

  private sendSignal(msg: SignalMsg): void {
    if (this.ws?.readyState === WebSocket.OPEN) {
      this.ws.send(JSON.stringify(msg));
    }
  }

  private async onSignal(raw: unknown): Promise<void> {
    // relay 帧不在 SignalMsg SSOT 内：先自解析（parseSignal 会把未知 tag 剥成 {t}，
    // 字段全丢），非 relay 帧才走既有 SSOT 信令路径。
    const relay = parseRelayFrame(raw);
    if (relay) {
      this.handleRelayFrame(relay);
      return;
    }
    const parsed = parseSignal(typeof raw === 'string' ? raw : '');
    if (!isInboundSignal(parsed)) return;
    // relay 兜底后 pc 已拆，但 e2ee-pubkey/peer-leave/error 仍须处理（绑定与收尾）。
    if (!this.pc && this.transport !== 'wss-relay') return;
    await this.handleSignalMessage(parsed, this.pc);
  }

  private handleRelayFrame(frame: RelayInFrame): void {
    if (this.closed || this.transport !== 'wss-relay') return;
    const wire = this.wire;
    if (!(wire instanceof WssRelayWire)) return;
    switch (frame.t) {
      case 'relay-open-ack': {
        // caps 决定明文形态：含 terminal-bare → 裸字节；否则保持 mux 语义。
        this.relayCaps = frame.caps;
        this.wireMode = frame.caps.includes(RELAY_TERMINAL_BARE_CAP) ? 'terminal-bare' : 'mux';
        this.notifyTransport();
        wire.handleOpenAck(frame.cid, frame.caps); // → onopen → E2EE 握手首帧 relay-data
        return;
      }
      case 'relay-data':
        wire.handleData(frame.cid, frame.seq, frame.data);
        return;
      case 'relay-ack':
        wire.handleAck(frame.cid, frame.ack);
        return;
      case 'relay-close':
        wire.handleClose(frame.reason);
        return;
    }
  }

  /**
   * 切 WSS relay 兜底：拆 WebRTC（抑制其重连边沿）、同信令 WS 发 relay-open，
   * ack 后经 attachWire 的 onopen 走既有 E2EE 握手。仅在 host 在房、信令 open、
   * 尚未接通时可切；返回是否已启动。状态保持 connecting，不进 error 态。
   */
  private startRelayFallback(reason: string): boolean {
    if (this.closed || this.transport === 'wss-relay') return false;
    if (this.state === 'connected' || this.state === 'handshaking' || this.state === 'error') return false;
    if (!this.hostPresent || !this.offerStarted) return false;
    if (this.ws?.readyState !== WebSocket.OPEN) return false;
    if (this.wire?.isOpen('control')) return false; // DataChannel 已开：ICE 实际已通
    if (this.pc?.iceConnectionState === 'connected' || this.pc?.iceConnectionState === 'completed') return false;

    this.transport = 'wss-relay';
    this.relayFallbackReason = reason;
    this.relayCounters.fallbacks++;
    this.clearIceFallbackTimer();
    this.clearDisconnectedWatchdog();
    this.clearIceRestartDeadline();
    console.log('[cloud-controller] ICE unavailable, falling back to WSS relay', {
      reason,
      transport: 'wss-relay',
      localIceCount: this.localIceCount,
      remoteIceCount: this.remoteIceCount,
    });

    // 先摘 wire 再关旧通道：旧 dc/pc 的 close 回调因 identity 不符被忽略，不误触发重连。
    const oldWire = this.wire;
    this.wire = null;
    oldWire?.close();
    if (this.pc) {
      const pc = this.pc;
      this.pc = null;
      pc.onicecandidate = pc.onicegatheringstatechange = pc.ondatachannel = pc.onconnectionstatechange = null;
      try { pc.close(); } catch { /* ignore */ }
    }
    // 新传输 = 新 E2EE 会话：清旧会话/绑定/分片/队列（host 将经信令重报 e2ee-pubkey）。
    this.ephemeral = null;
    this.session = null;
    this.paneSession = null;
    this.handshakeDone = false;
    this.paneLaneReady = false;
    this.paneLaneProbeSent = false;
    this.sendMsgId = 0;
    this.paneSendMsgId = 0;
    this.outbound.clear();
    this.reassembler.reset();
    this.paneReassembler.reset();
    this.resetBinding();
    this.wireMode = 'mux';
    this.relayCaps = [];

    const ws = this.ws;
    const wire = new WssRelayWire((frame) => {
      if (ws.readyState !== WebSocket.OPEN) return false;
      ws.send(JSON.stringify(frame));
      return true;
    });
    this.wire = wire;
    this.attachWire(wire);
    this.setState('connecting');
    this.armConnectWatchdog(); // relay 腿单独限期：ack/握手不来仍报可读错误
    this.notifyTransport();
    wire.open(); // relay-open{v:1,caps}
    return true;
  }

  /** offer 后 ICE_FALLBACK_MS 未接通（通道未开）→ relay 兜底。 */
  private armIceFallbackTimer(): void {
    this.clearIceFallbackTimer();
    this.iceFallbackTimer = setTimeout(() => {
      this.iceFallbackTimer = null;
      if (this.closed || this.state !== 'connecting') return;
      this.startRelayFallback('ice-timeout');
    }, ICE_FALLBACK_MS);
  }

  private clearIceFallbackTimer(): void {
    if (this.iceFallbackTimer) { clearTimeout(this.iceFallbackTimer); this.iceFallbackTimer = null; }
  }

  private async handleSignalMessage(msg: SignalIn, pc: RTCPeerConnection | null): Promise<void> {
    if (pc !== this.pc || this.closed) return;
    switch (msg.t) {
      case 'welcome':
        this.handleWelcome(msg);
        return;
      case 'peer-join':
        if (msg.role === 'host') {
          this.hostPresent = true;
          await this.startOffer();
        }
        return;
      case 'peer-leave':
        this.hostPresent = msg.role === 'host' ? false : this.hostPresent;
        if (msg.role === 'host' && !this.closed && this.state === 'connecting') {
          this.fail('对端（host）已离开', 'NETWORK');
        } else if (msg.role === 'host' && !this.closed) {
          this.teardownTransport();
          this.resetBinding();
          this.scheduleReconnect('对端（host）已离开');
        }
        return;
      case 'answer':
        if (pc) await this.handleAnswer(pc, msg.sdp);
        return;
      case 'ice':
        if (pc) await this.handleIce(pc, msg.candidate);
        return;
      case 'e2ee-pubkey':
        this.handlePeerKey(msg.pubkey);
        return;
      case 'error':
        this.handleSignalError(msg);
        return;
      default:
        return;
    }
  }

  private async handleWelcome(msg: Extract<SignalIn, { t: 'welcome' }>): Promise<void> {
    this.hostPresent = !!msg.peerPresent;
    if (msg.peerPresent) await this.startOffer();
    else this.cb.onError?.('远程主机当前不在线，正在等待其上线…', 'HOST_OFFLINE');
  }

  private async handleAnswer(pc: RTCPeerConnection, sdp: string): Promise<void> {
    this.answerReceived = true;
    this.remoteDescriptionReady = false;
    try {
      await pc.setRemoteDescription({ type: 'answer', sdp });
      if (pc !== this.pc || this.closed) return;
      while (this.pendingRemoteIce.length > 0) {
        await this.addRemoteIce(pc, this.pendingRemoteIce.shift()!);
        if (pc !== this.pc || this.closed) return;
      }
      this.remoteDescriptionReady = true;
    } catch (error) {
      if (pc === this.pc && !this.closed) {
        this.fail(error instanceof Error ? error.message : '处理 answer 失败', 'INTERNAL');
      }
    }
  }

  private async handleIce(pc: RTCPeerConnection, candidate: unknown): Promise<void> {
    if (!candidate) return;
    this.remoteIceCount++;
    if (!this.remoteDescriptionReady) {
      if (this.pendingRemoteIce.length >= 64) {
        this.fail('远端 ICE 候选过多，已停止本次连接', 'INTERNAL');
        this.teardownTransport();
        return;
      }
      this.pendingRemoteIce.push(candidate as RTCIceCandidateInit);
      return;
    }
    await this.addRemoteIce(pc, candidate as RTCIceCandidateInit);
  }

  private async addRemoteIce(pc: RTCPeerConnection, candidate: RTCIceCandidateInit): Promise<void> {
    try {
      await pc.addIceCandidate(candidate);
    } catch {
      if (pc === this.pc && !this.closed) this.rejectedIceCount++;
    }
  }

  private resetIceNegotiation(): void {
    this.pendingRemoteIce = [];
    this.answerReceived = this.remoteDescriptionReady = false;
    this.localIceCount = this.remoteIceCount = this.rejectedIceCount = 0;
  }

  private handlePeerKey(pubkey: string): void {
    const key = base64ToBytes(pubkey);
    if (!key) return;
    this.peerSigKey = key;
    this.decideBinding();
  }

  private handleSignalError(msg: Extract<SignalIn, { t: 'error' }>): void {
    if (msg.code === SUPERSEDED_CODE) return;
    if (msg.code && TERMINAL_ERROR_CODES.has(msg.code)) {
      this.fail(msg.message || '信令错误', msg.code);
    } else {
      this.cb.onError?.(msg.message || '信令错误', msg.code);
    }
  }


  private async startOffer(): Promise<void> {
    if (this.offerStarted || this.closed) return;
    const pc = this.pc;
    if (!pc) return;
    this.offerStarted = true;
    try {
      const offer = await pc.createOffer();
      if (pc !== this.pc || this.closed) return;
      await pc.setLocalDescription(offer);
      if (pc !== this.pc || this.closed) return;
      this.sendSignal({ t: 'offer', sdp: offer.sdp ?? '' });
      this.armIceFallbackTimer();
    } catch (e: unknown) {
      if (pc !== this.pc || this.closed) return;
      this.offerStarted = false; // 允许后续重试
      this.fail(e instanceof Error ? e.message : '创建 offer 失败', 'INTERNAL');
    }
  }

  // ─── 断线自动重连（弱网 P1）─────────────────────────────────────────────────
  // 让 provider 断线后真正重连并重新 setState('connected')，自动激活 L2 RpcClient 的
  // onReconnected 重订阅 + 重连 reject/重握手（rpcClient.handleStateChange）。复用既有
  // setupPeerConnection/openSignaling，不另写一套传输逻辑；退避口径与 LAN 完全一致。

  /** 排一次退避重连。connected→disconnected 边沿驱动 L2 reject 在途请求。幂等（已排则跳过）。 */
  private scheduleReconnect(reason?: string): void {
    if (this.closed || this.reconnectTimer) return;
    this.clearDisconnectedWatchdog();
    this.clearIceRestartDeadline();
    if (reason) this.cb.onError?.(reason, 'NETWORK');
    // connected → disconnected 边沿：L2 据此 reject 在途请求（rpcClient.handleStateChange）。
    this.setState('disconnected');
    const n = this.reconnectAttempts++;
    const base = backoffMs(n); // R17-RECONN shipped path
    const delay = Math.round(base + base * 0.3 * secureRandomUnit()); // ±30% 抖动
    // §diagnostic: 记录重连调度
    console.log('[cloud-controller] scheduleReconnect', { reason, attempt: n, delayMs: delay });
    this.reconnectTimer = setTimeout(() => {
      this.reconnectTimer = null;
      void this.reconnect();
    }, delay);
  }

  /** 一次重连尝试：信令仍在 + pc 未关 → ICE restart（同 cid 重协商，最省）；否则整体重建。 */
  private async reconnect(): Promise<void> {
    if (this.closed) return;
    this.setState('connecting');
    const canIceRestart =
      this.transport === 'webrtc' &&
      this.ws?.readyState === WebSocket.OPEN &&
      !!this.pc &&
      this.pc.connectionState !== 'closed' &&
      !this.iceRestartTried;
    if (canIceRestart && this.pc) {
      this.iceRestartTried = true;
      try {
        this.offerStarted = false;
        const offer = await this.pc.createOffer({ iceRestart: true });
        await this.pc.setLocalDescription(offer);
        this.sendSignal({ t: 'offer', sdp: offer.sdp ?? '' });
        this.offerStarted = true;
        this.armIceFallbackTimer();
        this.armIceRestartDeadline(); // 限期内未恢复 → 升级为整体重建
        return;
      } catch {
        // ICE restart 失败 → 落到整体重建。
      }
    }
    this.rebuildAll();
  }

  /**
   * 回前台唤醒探活（由 cloudControllerBoot 的 visibilitychange/online/focus 监听器调用）。
   * token 已由调用方刷新完毕，此处只需跳过退避等待、立即重连。
   * 幂等：已处于 connected / connecting / handshaking 时无操作。
   */
  public wakeUp(): void {
    if (this.closed) return;
    if (
      this.state === 'connected' ||
      this.state === 'connecting' ||
      this.state === 'handshaking'
    ) return;
    // 已断线（disconnected / error）：取消待定的退避 timer，重置计数，立刻重连。
    if (this.reconnectTimer) {
      clearTimeout(this.reconnectTimer);
      this.reconnectTimer = null;
    }
    this.reconnectAttempts = 0;
    void this.reconnect();
  }

  /** 整体重建：拆旧 pc/dc/ws，复用缓存 iceServers 重建（弱网下不再发 API）。 */
  private rebuildAll(): void {
    this.clearIceRestartDeadline();
    this.teardownTransport();
    if (this.closed) return;
    this.iceRestartTried = false; // 新 pc：下一次抖动可再尝试 ICE restart
    this.offerStarted = false;
    this.hostPresent = false;
    this.resetBinding();
    this.armConnectWatchdog(); // 重建也受限期约束，永不无限「连接中」
    if (this.iceServers.length === 0) {
      void this.refetchIceAndBuild();
      return;
    }
    this.setupPeerConnection(this.iceServers);
    this.openSignaling(this.hostDevice);
  }

  /** 缓存为空（极端）时取一次 ICE 再重建；失败则继续退避重连。 */
  private async refetchIceAndBuild(): Promise<void> {
    try {
      const res = await getIceServers(this._token());
      this.iceServers = res.iceServers ?? [];
    } catch {
      if (!this.closed) this.scheduleReconnect('获取 ICE 服务器失败');
      return;
    }
    if (this.closed) return;
    this.setupPeerConnection(this.iceServers);
    this.openSignaling(this.hostDevice);
  }

  /** 关闭 pc/dc/ws 并解绑回调（不置 closed、不 setState）——供重连重建复用。 */
  private teardownTransport(): void {
    this.resetIceNegotiation();
    this.clearIceFallbackTimer();
    if (this.wire) {
      const wire = this.wire;
      this.wire = null; // 先摘除：close 回调 identity 不符，不误触发重连
      wire.close(); // relay 时尽力发 relay-close
    }
    this.transport = 'webrtc';
    this.wireMode = 'mux';
    this.relayCaps = [];
    this.relayFallbackReason = undefined;
    if (this.pc) {
      this.pc.onicecandidate = this.pc.onicegatheringstatechange = this.pc.ondatachannel = this.pc.onconnectionstatechange = null;
      try { this.pc.close(); } catch { /* ignore */ }
      this.pc = null;
    }
    if (this.ws) {
      this.ws.onmessage = this.ws.onerror = this.ws.onclose = null;
      try { this.ws.close(); } catch { /* ignore */ }
      this.ws = null;
    }
    this.outbound.clear();
    this.ephemeral = null;
    this.session = null;
    this.paneSession = null;
    this.paneLaneReady = false;
    this.paneLaneProbeSent = false;
    this.paneReassembler.reset();
    this.sendMsgId = 0;
    this.paneSendMsgId = 0;
    this.handshakeDone = false;
  }

  /** 'disconnected'（ICE 抖动）看门狗：超时仍未自愈回 connected → 重连。 */
  private armDisconnectedWatchdog(): void {
    if (this.disconnectedTimer || this.closed) return;
    this.disconnectedTimer = setTimeout(() => {
      this.disconnectedTimer = null;
      if (this.closed) return;
      if (this.pc?.connectionState === 'connected') return; // 自愈
      this.scheduleReconnect('WebRTC 连接中断');
    }, DISCONNECTED_WATCHDOG_MS);
  }

  private clearDisconnectedWatchdog(): void {
    if (this.disconnectedTimer) { clearTimeout(this.disconnectedTimer); this.disconnectedTimer = null; }
  }

  /** ICE restart 升级看门狗：限期内未回 connected → 整体重建。 */
  private armIceRestartDeadline(): void {
    this.clearIceRestartDeadline();
    this.iceRestartTimer = setTimeout(() => {
      this.iceRestartTimer = null;
      if (this.closed) return;
      if (this.pc?.connectionState === 'connected') return; // restart 成功
      this.rebuildAll();
    }, ICE_RESTART_DEADLINE_MS);
  }

  private clearIceRestartDeadline(): void {
    if (this.iceRestartTimer) { clearTimeout(this.iceRestartTimer); this.iceRestartTimer = null; }
  }

  disconnect(): void {
    this.closed = true;
    if (this.reconnectTimer) { clearTimeout(this.reconnectTimer); this.reconnectTimer = null; }
    this.clearDisconnectedWatchdog();
    this.clearIceRestartDeadline();
    this.clearConnectWatchdog();
    this.clearIceFallbackTimer();
    this.teardownTransport();
    this.offerStarted = false;
    // B3：清宽限计时防泄漏（bindingMode 保留供断开后诊断读取，下次 connect 再整体重置）。
    if (this.bindTimer) {
      clearTimeout(this.bindTimer);
      this.bindTimer = null;
    }
    this.setState('disconnected');
  }
}

/** 把 DataChannel message data（ArrayBuffer / Blob 暂不支持）转为 Uint8Array。 */
function toBytes(data: unknown): Uint8Array | null {
  if (data instanceof ArrayBuffer) return new Uint8Array(data);
  if (ArrayBuffer.isView(data)) {
    const v = data as ArrayBufferView;
    return new Uint8Array(v.buffer, v.byteOffset, v.byteLength);
  }
  return null;
}
