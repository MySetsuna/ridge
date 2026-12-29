// controllerCloudProvider 单测（契约 §5 信令 / §7 E2EE）。
//
// 用 fake signaling WebSocket + fake RTCPeerConnection/RTCDataChannel 驱动整条
// offerer 流程，验证：
//   • offer 创建 + 发出（controller=offerer，契约 §5.1）；信令 URL/role=controller。
//   • DataChannel(label="ridge", ordered) 由 controller 主动创建。
//   • §7.1 E2EE 握手：本端发 0x01||pub32；用 dir=1（DIR_CONTROLLER_TO_HOST）的 session
//     与一个 dir=0 的 host session 互通（onFrame 解密上抛、sendFrame 加密发出）。
//   • 状态机：disconnected → connecting → handshaking → connected → disconnected。
//   • peer-leave / 信令 error / 非握手首帧的失败路径。

import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';
import {
  E2eeSession,
  DIR_HOST_TO_CONTROLLER,
  generateEphemeralKeyPair,
  encodeHandshakeFrame,
  encodeSignedHandshakeFrame,
  decodeHandshakeFrame,
  deriveSessionKey,
  bytesToBase64,
  base64ToBytes,
  BYE_REASON_SIGNATURE_INVALID,
  type EphemeralKeyPair,
} from './e2ee';
import { CHANNEL, demuxFrame, encodePaneLaneReadyFrame } from '@ridge/remote';
import { encodeChunks, ChunkReassembler } from '@ridge/remote';
import type { CloudConnectionState } from '@ridge/remote';

// ── 传输层分片测试帮手（握手后业务帧都经 cloudChunk 封装：单帧 = 0x00||ciphertext）──
/** 把单帧密文包成 provider 期望的 SINGLE 线消息（用于 dc.deliver 模拟入站业务帧）。 */
function wrapSingle(ciphertext: Uint8Array): Uint8Array {
  return encodeChunks(ciphertext, 0)[0];
}
/** 从 provider 发出的（单条）线消息还原出密文（用于断言出站业务帧）。 */
function unwrapSingle(wire: Uint8Array): Uint8Array {
  const ct = new ChunkReassembler().push(wire);
  if (!ct) throw new Error('test: failed to reassemble single wire frame');
  return ct;
}

// getIceServers 网络调用 mock 掉；BASE_DOMAIN 用真实常量。
vi.mock('./apiClient', async (importOriginal) => {
  const actual = await importOriginal<typeof import('./apiClient')>();
  return {
    ...actual,
    getIceServers: vi.fn(async () => ({ iceServers: [{ urls: 'stun:stun.l.google.com:19302' }] })),
  };
});

// ── Fake WebRTC / WebSocket harness ──────────────────────────────────────────

/** 测试可驱动的 fake DataChannel。 */
class FakeDataChannel {
  binaryType = 'blob';
  readyState: 'connecting' | 'open' | 'closing' | 'closed' = 'connecting';
  onopen: (() => void) | null = null;
  onclose: (() => void) | null = null;
  onmessage: ((ev: { data: unknown }) => void) | null = null;
  /** provider rawSend 出来的二进制帧（ArrayBuffer）。 */
  sent: ArrayBuffer[] = [];

  constructor(
    readonly label: string,
    readonly init?: RTCDataChannelInit,
  ) {}

  send(data: ArrayBuffer): void {
    this.sent.push(data);
  }
  close(): void {
    this.readyState = 'closed';
  }

  // ── 测试驱动 ──
  /** 模拟 DTLS/SCTP 建立完成，channel open。 */
  fireOpen(): void {
    this.readyState = 'open';
    this.onopen?.();
  }
  /** 模拟从对端（host）收到一帧二进制数据。 */
  deliver(bytes: Uint8Array): void {
    this.onmessage?.({
      data: bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength),
    });
  }
  /** 取最近一帧 sent，转回 Uint8Array。 */
  lastSent(): Uint8Array {
    return new Uint8Array(this.sent[this.sent.length - 1]);
  }
}

/** 测试可驱动的 fake RTCPeerConnection。 */
class FakePeerConnection {
  onicecandidate: ((ev: { candidate: { toJSON: () => RTCIceCandidateInit } | null }) => void) | null = null;
  onconnectionstatechange: (() => void) | null = null;
  ondatachannel: ((ev: { channel: FakeDataChannel }) => void) | null = null;
  connectionState: RTCPeerConnectionState = 'new';
  iceConnectionState: RTCIceConnectionState = 'new';

  localDescription: RTCSessionDescriptionInit | null = null;
  remoteDescription: RTCSessionDescriptionInit | null = null;
  addedCandidates: RTCIceCandidateInit[] = [];
  channel: FakeDataChannel | null = null;
  paneChannel: FakeDataChannel | null = null;

  constructor(readonly config?: RTCConfiguration) {
    FakePeerConnection.instances.push(this);
  }
  static instances: FakePeerConnection[] = [];

  createDataChannel(label: string, init?: RTCDataChannelInit): FakeDataChannel {
    const channel = new FakeDataChannel(label, init);
    if (label === 'ridge') this.channel = channel;
    else if (label === 'ridge-pane') this.paneChannel = channel;
    return channel;
  }
  async createOffer(): Promise<RTCSessionDescriptionInit> {
    return { type: 'offer', sdp: 'fake-offer-sdp' };
  }
  async createAnswer(): Promise<RTCSessionDescriptionInit> {
    return { type: 'answer', sdp: 'fake-answer-sdp' };
  }
  async setLocalDescription(d: RTCSessionDescriptionInit): Promise<void> {
    this.localDescription = d;
  }
  async setRemoteDescription(d: RTCSessionDescriptionInit): Promise<void> {
    this.remoteDescription = d;
  }
  async addIceCandidate(c: RTCIceCandidateInit): Promise<void> {
    if (!this.remoteDescription) throw new DOMException('No remote description', 'InvalidStateError');
    this.addedCandidates.push(c);
  }
  close(): void {
    this.connectionState = 'closed';
  }
}

/** 测试可驱动的 fake signaling WebSocket。 */
class FakeWebSocket {
  static OPEN = 1;
  static instances: FakeWebSocket[] = [];
  readyState = FakeWebSocket.OPEN;
  onmessage: ((ev: { data: unknown }) => void) | null = null;
  onerror: (() => void) | null = null;
  onclose: (() => void) | null = null;
  /** 客户端经信令发出的 JSON 文本。 */
  sent: string[] = [];

  constructor(readonly url: string) {
    FakeWebSocket.instances.push(this);
  }
  send(data: string): void {
    this.sent.push(data);
  }
  close(): void {
    this.readyState = 3; // CLOSED
  }

  // ── 测试驱动 ──
  deliver(msg: unknown): void {
    this.onmessage?.({ data: JSON.stringify(msg) });
  }
  sentParsed(): Array<Record<string, unknown>> {
    return this.sent.map((s) => JSON.parse(s) as Record<string, unknown>);
  }
}

// 安装全局 fake（jsdom 无 WebRTC；node 无 WebSocket/RTCPeerConnection）。
function installGlobals(): void {
  (globalThis as unknown as { RTCPeerConnection: unknown }).RTCPeerConnection =
    FakePeerConnection as unknown as typeof RTCPeerConnection;
  (globalThis as unknown as { WebSocket: unknown }).WebSocket =
    FakeWebSocket as unknown as typeof WebSocket;
}

/** 等待所有挂起的 microtask（provider 内部 async 信令处理）。 */
const flush = () => new Promise<void>((r) => setTimeout(r, 0));

// 延迟导入：确保 vi.mock + 全局 fake 在 provider 求值前生效。
async function loadProvider() {
  return await import('./controllerCloudProvider');
}

const CONFIG = { userToken: 'user-jwt-abc', username: 'alice' };
const HOST_DEVICE = 'my-laptop';

describe('ControllerCloudProvider', () => {
  beforeEach(() => {
    FakePeerConnection.instances = [];
    FakeWebSocket.instances = [];
    installGlobals();
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('连信令时 URL 用 role=controller + room={hostDevice}-{username} + user token', async () => {
    const { ControllerCloudProvider } = await loadProvider();
    const provider = new ControllerCloudProvider(CONFIG);
    await provider.connect(HOST_DEVICE);
    await flush();

    expect(FakeWebSocket.instances).toHaveLength(1);
    const url = FakeWebSocket.instances[0].url;
    expect(url).toContain(`wss://my-laptop-alice.`);
    expect(url).toContain('role=controller');
    expect(url).toContain('token=user-jwt-abc');
  });

  it('信令 URL 携带 cli（契约 §5.3 同实例顶替）', async () => {
    const { ControllerCloudProvider } = await loadProvider();
    const provider = new ControllerCloudProvider(CONFIG);
    await provider.connect(HOST_DEVICE);
    await flush();
    const url = FakeWebSocket.instances[0].url;
    expect(url).toMatch(/[?&]role=controller/);
    expect(url).toMatch(/[?&]cli=[A-Za-z0-9._%-]+/);
  });

  it('controller=offerer：收 welcome(peerPresent) 后创建 ridge ordered DataChannel + 发 offer', async () => {
    const { ControllerCloudProvider } = await loadProvider();
    const provider = new ControllerCloudProvider(CONFIG);
    await provider.connect(HOST_DEVICE);
    await flush();

    const pc = FakePeerConnection.instances[0];
    // DataChannel 在 setupPeerConnection 时即主动创建（offerer）。
    expect(pc.channel).not.toBeNull();
    expect(pc.channel!.label).toBe('ridge');
    expect(pc.channel!.init?.ordered).toBe(true);
    expect(pc.paneChannel?.label).toBe('ridge-pane');
    expect(pc.paneChannel?.init?.ordered).toBe(true);

    // host 已在房 → welcome(peerPresent:true) → controller 发 offer。
    const ws = FakeWebSocket.instances[0];
    ws.deliver({ t: 'welcome', room: 'my-laptop-alice', role: 'controller', peerPresent: true });
    await flush();

    expect(pc.localDescription).toEqual({ type: 'offer', sdp: 'fake-offer-sdp' });
    const offerMsgs = ws.sentParsed().filter((m) => m.t === 'offer');
    expect(offerMsgs).toHaveLength(1);
    expect(offerMsgs[0].sdp).toBe('fake-offer-sdp');
  });

  it('收 peer-join(host) 后才发 offer；welcome(peerPresent:false) 不发；双触发只发一次', async () => {
    const { ControllerCloudProvider } = await loadProvider();
    const provider = new ControllerCloudProvider(CONFIG);
    await provider.connect(HOST_DEVICE);
    await flush();
    const ws = FakeWebSocket.instances[0];

    // host 未在房：不发 offer。
    ws.deliver({ t: 'welcome', room: 'my-laptop-alice', role: 'controller', peerPresent: false });
    await flush();
    expect(ws.sentParsed().filter((m) => m.t === 'offer')).toHaveLength(0);

    // host 进房 → 发 offer。
    ws.deliver({ t: 'peer-join', role: 'host' });
    await flush();
    // 再来一条（如重复/race）→ 幂等，仍只一条 offer。
    ws.deliver({ t: 'peer-join', role: 'host' });
    await flush();
    expect(ws.sentParsed().filter((m) => m.t === 'offer')).toHaveLength(1);
  });

  it('buffers ICE before and during answer application, then drains in order', async () => {
    const { ControllerCloudProvider } = await loadProvider();
    const provider = new ControllerCloudProvider(CONFIG);
    await provider.connect(HOST_DEVICE);
    const pc = FakePeerConnection.instances[0];
    const ws = FakeWebSocket.instances[0];
    let apply!: () => void;
    pc.setRemoteDescription = async (description) => {
      await new Promise<void>((resolve) => { apply = resolve; });
      pc.remoteDescription = description;
    };
    const first = { candidate: 'early', sdpMid: '0' };
    const second = { candidate: 'while-applying', sdpMid: '0' };
    ws.deliver({ t: 'ice', candidate: first });
    ws.deliver({ t: 'answer', sdp: 'host-answer' });
    ws.deliver({ t: 'ice', candidate: second });
    await flush();
    expect(pc.addedCandidates).toEqual([]);
    apply();
    await flush();
    expect(pc.addedCandidates).toEqual([first, second]);
    provider.disconnect();
  });

  it.each([false, true])('isolates an obsolete answer (reject=%s) and pending ICE after reconnect', async (rejected) => {
    const { ControllerCloudProvider } = await loadProvider();
    const errors = vi.fn();
    const provider = new ControllerCloudProvider(CONFIG, { onError: errors });
    await provider.connect(HOST_DEVICE);
    const old = FakePeerConnection.instances[0];
    const oldWs = FakeWebSocket.instances[0];
    let settle!: () => void;
    old.setRemoteDescription = (description) => new Promise((done, fail) => {
      settle = () => {
        if (rejected) fail(new Error('obsolete answer'));
        else { old.remoteDescription = description; done(); }
      };
    });
    oldWs.deliver({ t: 'ice', candidate: { candidate: 'old', sdpMid: '0' } });
    oldWs.deliver({ t: 'answer', sdp: 'old-answer' });
    provider.disconnect();
    await provider.connect(HOST_DEVICE);
    const next = FakePeerConnection.instances.at(-1)!;
    FakeWebSocket.instances.at(-1)!.deliver({ t: 'answer', sdp: 'new-answer' });
    settle();
    await flush();
    expect(next.addedCandidates).toEqual([]);
    expect(errors).not.toHaveBeenCalled();
    expect(provider.getState()).toBe('connecting');
    provider.disconnect();
  });

  it('rejects an unbounded early ICE stream and closes the peer', async () => {
    const { ControllerCloudProvider } = await loadProvider();
    const provider = new ControllerCloudProvider(CONFIG);
    await provider.connect(HOST_DEVICE);
    const pc = FakePeerConnection.instances[0];
    for (let n = 0; n < 65; n++) {
      FakeWebSocket.instances[0].deliver({ t: 'ice', candidate: { candidate: `early-${n}`, sdpMid: '0' } });
    }
    await flush();
    expect(provider.getState()).toBe('error');
    expect(pc.connectionState).toBe('closed');
    provider.disconnect();
  });

  it('keeps draining valid buffered candidates after one is rejected', async () => {
    const { ControllerCloudProvider } = await loadProvider();
    const provider = new ControllerCloudProvider(CONFIG);
    await provider.connect(HOST_DEVICE);
    const pc = FakePeerConnection.instances[0];
    const add = pc.addIceCandidate.bind(pc);
    pc.addIceCandidate = async (candidate) => {
      if (candidate.candidate === 'invalid') throw new Error('invalid candidate');
      await add(candidate);
    };
    const ws = FakeWebSocket.instances[0];
    ws.deliver({ t: 'ice', candidate: { candidate: 'invalid', sdpMid: '0' } });
    ws.deliver({ t: 'ice', candidate: { candidate: 'valid', sdpMid: '0' } });
    ws.deliver({ t: 'answer', sdp: 'answer' });
    await flush();
    expect(pc.addedCandidates.map((c) => c.candidate)).toEqual(['valid']);
    expect(provider.getState()).toBe('connecting');
    provider.disconnect();
  });

  it.each([
    ['no-answer', '未收到主机 answer'],
    ['pending-answer', 'answer 尚未完成应用'],
    ['ice', 'ICE 候选未连通'],
    ['datachannel', 'ICE 已接通，数据通道尚未打开'],
    ['handshake', '加密握手未完成'],
  ])('reports the actual timeout stage: %s', async (stage, expected) => {
    vi.useFakeTimers();
    const { ControllerCloudProvider } = await loadProvider();
    const errors = vi.fn();
    const provider = new ControllerCloudProvider(CONFIG, { onError: errors });
    try {
      await provider.connect(HOST_DEVICE);
      const ws = FakeWebSocket.instances[0];
      const pc = FakePeerConnection.instances[0];
      ws.deliver({ t: 'peer-join', role: 'host' });
      await vi.advanceTimersByTimeAsync(0);
      if (stage === 'pending-answer') pc.setRemoteDescription = () => new Promise(() => {});
      if (stage !== 'no-answer') ws.deliver({ t: 'answer', sdp: 'answer' });
      if (stage === 'datachannel') pc.iceConnectionState = 'connected';
      if (stage === 'handshake') pc.channel!.fireOpen();
      await vi.advanceTimersByTimeAsync(30_000);
      if (stage === 'no-answer' || stage === 'pending-answer' || stage === 'ice') {
        // ICE 未连通不再直接报错：12s 先 relay-open 兜底，relay 腿再限期 30s，
        // ack 始终不来才报可读错误（阶段信息保留在 relay 错误文案里）。
        expect(ws.sentParsed().filter((m) => m.t === 'relay-open')).toHaveLength(1);
        expect(provider.getState()).toBe('connecting');
        expect(provider.getTransportInfo().transport).toBe('wss-relay');
        await vi.advanceTimersByTimeAsync(30_000);
        expect(errors).toHaveBeenLastCalledWith(
          expect.stringContaining('WSS relay 未收到 relay-open-ack'),
          'HOST_UNREACHABLE',
        );
      } else {
        expect(errors).toHaveBeenLastCalledWith(expect.stringContaining(expected), 'HOST_UNREACHABLE');
      }
      expect(errors).not.toHaveBeenCalledWith(expect.stringContaining('NAT'), expect.anything());
    } finally {
      provider.disconnect();
      vi.useRealTimers();
    }
  });

  it('收 host answer → setRemoteDescription(answer)；trickle ICE 双向转发', async () => {
    const { ControllerCloudProvider } = await loadProvider();
    const provider = new ControllerCloudProvider(CONFIG);
    await provider.connect(HOST_DEVICE);
    await flush();
    const pc = FakePeerConnection.instances[0];
    const ws = FakeWebSocket.instances[0];

    ws.deliver({ t: 'peer-join', role: 'host' });
    await flush();

    // host 回 answer。
    ws.deliver({ t: 'answer', sdp: 'host-answer-sdp' });
    await flush();
    expect(pc.remoteDescription).toEqual({ type: 'answer', sdp: 'host-answer-sdp' });

    // 本端 ICE candidate → 经信令以 t:'ice' 转发。
    pc.onicecandidate?.({ candidate: { toJSON: () => ({ candidate: 'cand-1', sdpMid: '0' }) } });
    const iceOut = ws.sentParsed().filter((m) => m.t === 'ice');
    expect(iceOut).toHaveLength(1);
    expect((iceOut[0].candidate as RTCIceCandidateInit).candidate).toBe('cand-1');

    // 收对端 ICE → addIceCandidate。
    ws.deliver({ t: 'ice', candidate: { candidate: 'host-cand', sdpMid: '0' } });
    await flush();
    expect(pc.addedCandidates).toHaveLength(1);
    expect(pc.addedCandidates[0].candidate).toBe('host-cand');

    // ICE 收尾（candidate:null）不应入队（仅非空才 addIceCandidate）。
    ws.deliver({ t: 'ice', candidate: null });
    await flush();
    expect(pc.addedCandidates).toHaveLength(1);
  });

  it('状态机：disconnected → connecting → handshaking → connected', async () => {
    const { ControllerCloudProvider } = await loadProvider();
    const states: CloudConnectionState[] = [];
    const provider = new ControllerCloudProvider(CONFIG, { onState: (s) => states.push(s) });

    expect(provider.getState()).toBe('disconnected');
    await provider.connect(HOST_DEVICE);
    await flush();
    expect(provider.getState()).toBe('connecting');

    const pc = FakePeerConnection.instances[0];
    const dc = pc.channel!;
    // DataChannel open → handshaking + 发握手帧。
    dc.fireOpen();
    expect(provider.getState()).toBe('handshaking');

    // 完成握手（见专门的 E2EE 测试）后到 connected。
    completeHandshakeFromHost(dc);
    expect(provider.getState()).toBe('connected');

    expect(states).toEqual(['connecting', 'handshaking', 'connected']);
  });

  it.each([CHANNEL.PANE_RAW, CHANNEL.TERMINAL])('encrypted pane tag %i retains its lane and independent counter', async (tag) => {
    const { ControllerCloudProvider } = await loadProvider();
    const received: Uint8Array[] = [];
    const provider = new ControllerCloudProvider(CONFIG, { onFrame: (b) => received.push(b) });
    await provider.connect(HOST_DEVICE);
    await flush();

    const pc = FakePeerConnection.instances[0];
    const dc = pc.channel!;
    const paneDc = pc.paneChannel!;
    paneDc.fireOpen();
    dc.fireOpen();

    // 1) controller 首帧 = 0x01 || ephemeral_pub(32)。
    const handshakeFrame = dc.lastSent();
    expect(handshakeFrame[0]).toBe(0x01);
    expect(handshakeFrame).toHaveLength(1 + 32);
    const ctrlPub = decodeHandshakeFrame(handshakeFrame);

    // 2) 模拟 host：用 dir=0 建 session，回自己的握手帧。
    const { hostSession, hostKp } = handshakeAsHost(ctrlPub, dc);
    expect(provider.getState()).toBe('connected');

    // Old hosts may expose an open-but-unwired ridge-pane channel. The
    // controller must keep pane output on ridge until an authenticated ready
    // marker arrives.
    const panePlain = new Uint8Array([tag, 0x01, 0x70, 0x6f, 0x6e, 0x65]);
    provider.sendFrame(panePlain);
    expect(paneDc.sent).toHaveLength(0);
    expect(dc.sent).toHaveLength(3); // handshake + probe + pane fallback
    hostSession.open(unwrapSingle(new Uint8Array(dc.sent[1]))); // consume the probe counter
    expect(hostSession.open(unwrapSingle(dc.lastSent()))).toEqual(panePlain);

    dc.deliver(wrapSingle(hostSession.seal(encodePaneLaneReadyFrame())));

    // 3) host → controller（dir=0）：provider 先重组分片再 open，经 onFrame 上抛明文。
    const hostPlain = new TextEncoder().encode('\x11{"jsonrpc":"2.0","method":"$/hello"}');
    dc.deliver(wrapSingle(hostSession.seal(hostPlain)));
    expect(received).toHaveLength(1);
    expect(received[0]).toEqual(hostPlain);

    // 4) controller → host（dir=1）：sendFrame 加密+分片，host 重组后用同 key/dir 能解。
    const ctrlPlain = new TextEncoder().encode('\x11{"jsonrpc":"2.0","id":1,"method":"read_file"}');
    provider.sendFrame(ctrlPlain);
    const onWire = unwrapSingle(dc.lastSent()); // 剥掉传输层 SINGLE tag → 还原密文
    // 密文首字节 = nonce[0] = dir，controller 发出方向必须是 dir=1（DIR_CONTROLLER_TO_HOST）。
    expect(onWire[0]).toBe(1);
    expect(hostSession.open(onWire)).toEqual(ctrlPlain);

    provider.sendFrame(panePlain);
    expect(paneDc.sent).toHaveLength(1);
    expect(dc.sent).toHaveLength(4); // handshake + probe + fallback pane + control
    const paneWire = unwrapSingle(paneDc.lastSent());
    expect(paneWire[0]).toBe(1);
    const paneHostKey = deriveSessionKey(hostKp.privateKey, hostKp.publicKey, ctrlPub);
    const paneHostSession = new E2eeSession(paneHostKey, DIR_HOST_TO_CONTROLLER);
    expect(paneHostSession.open(paneWire)).toEqual(panePlain);
  });

  it('negotiates the bulk lane on received terminal output without a raw-byte send', async () => {
    const { ControllerCloudProvider } = await loadProvider();
    const received: Uint8Array[] = [];
    const provider = new ControllerCloudProvider(CONFIG, { onFrame: frame => received.push(frame) });
    await provider.connect(HOST_DEVICE);
    await flush();
    const pc = FakePeerConnection.instances[0];
    const dc = pc.channel!;
    pc.paneChannel!.fireOpen();
    dc.fireOpen();
    const { hostSession } = handshakeAsHost(decodeHandshakeFrame(dc.lastSent()), dc);
    expect(dc.sent).toHaveLength(1);
    const packet = new Uint8Array([CHANNEL.TERMINAL, 1, 2]);
    dc.deliver(wrapSingle(hostSession.seal(packet)));
    expect(received).toEqual([packet]);
    expect(dc.sent).toHaveLength(2);
    expect(hostSession.open(unwrapSingle(dc.lastSent()))[0]).toBe(CHANNEL.CONTROL);
    provider.disconnect();
  });

  it('B3：信令公钥与握手公钥一致 → 绑定模式 enforced + connected', async () => {
    const { ControllerCloudProvider } = await loadProvider();
    const provider = new ControllerCloudProvider(CONFIG);
    await provider.connect(HOST_DEVICE);
    await flush();
    const dc = FakePeerConnection.instances[0].channel!;
    dc.fireOpen();
    const ctrlPub = decodeHandshakeFrame(dc.lastSent());
    handshakeAsHost(ctrlPub, dc); // 内部已发匹配的 e2ee-pubkey 信令
    expect(provider.getState()).toBe('connected');
    expect(provider.getKeyBindingMode()).toBe('enforced');
    // S1 遥测（F2）：enforced 终态恰好计一次，无宽限回落。
    expect(provider.bindingCounters).toEqual({ enforced: 1, relayTrust: 0, tofuChanged: 0 });
  });

  // S1-F3：TOFU 指纹变化本期 warn-only（不强拒），回落面必须可计数（iteration 8 G4）。
  it('S1-F3：合法 0x02 但 TOFU 指纹已变 → 告警 + tofuChanged 计数 +1，仍 enforced connected', async () => {
    const { ControllerCloudProvider } = await loadProvider();
    const { checkOrPinDeviceIdentity } = await import('./deviceTrust');
    const { buildIdBindContext, ID_BIND_DOMAIN } = await import('./e2ee');
    const { ed25519 } = await import('@noble/curves/ed25519.js');
    // 预 pin 一个**不同**的旧指纹（默认 store：node 下为模块级内存回退，跨调用共享）。
    checkOrPinDeviceIdentity(`${HOST_DEVICE}-${CONFIG.username}`, new Uint8Array(32).fill(0x77));

    const errors: string[] = [];
    const provider = new ControllerCloudProvider(CONFIG, { onError: (m) => errors.push(m) });
    await provider.connect(HOST_DEVICE);
    await flush();
    const dc = FakePeerConnection.instances[0].channel!;
    dc.fireOpen();
    const ctrlPub = decodeHandshakeFrame(dc.lastSent());

    // host：真设备身份密钥对 + 对 ID_BIND_DOMAIN||context 的合法 Ed25519 签名。
    const idPriv = new Uint8Array(32).fill(9);
    const idPub = ed25519.getPublicKey(idPriv);
    const hostEph = generateEphemeralKeyPair();
    const context = buildIdBindContext(hostEph.publicKey, ctrlPub, HOST_DEVICE, CONFIG.username);
    const domain = new TextEncoder().encode(ID_BIND_DOMAIN);
    const msg = new Uint8Array(domain.length + context.length);
    msg.set(domain, 0);
    msg.set(context, domain.length);
    dc.deliver(encodeSignedHandshakeFrame(hostEph.publicKey, idPub, ed25519.sign(msg, idPriv)));

    expect(provider.getState()).toBe('connected'); // warn-only：不断开
    expect(provider.getKeyBindingMode()).toBe('enforced');
    expect(provider.bindingCounters.tofuChanged).toBe(1);
    expect(errors.some((m) => m.includes('指纹变化'))).toBe(true);
    provider.disconnect();
  });

  it('B3：信令公钥 ≠ 握手公钥（relay-MITM 调包）→ 判 MITM 拒绝断开', async () => {
    const { ControllerCloudProvider } = await loadProvider();
    let errCode: string | undefined;
    const provider = new ControllerCloudProvider(CONFIG, { onError: (_m, code) => (errCode = code) });
    await provider.connect(HOST_DEVICE);
    await flush();
    const dc = FakePeerConnection.instances[0].channel!;
    const ws = FakeWebSocket.instances[0];
    dc.fireOpen();
    const ctrlPub = decodeHandshakeFrame(dc.lastSent());

    // host 的真实 DataChannel 握手用 hostKp；但信令旁路上报一个【不同】的公钥
    // （模拟 relay 在 E2EE 腿给 controller 调包了攻击者公钥）。
    const hostKp = generateEphemeralKeyPair();
    const attackerPub = generateEphemeralKeyPair().publicKey;
    ws.deliver({ t: 'e2ee-pubkey', pubkey: bytesToBase64(attackerPub) });
    // controller 仍能用 hostKp 派生 session，但握手公钥(hostKp) ≠ 信令公钥(attacker) → 拒绝。
    void deriveSessionKey(hostKp.privateKey, hostKp.publicKey, ctrlPub);
    dc.deliver(encodeHandshakeFrame(hostKp.publicKey));

    expect(errCode).toBe('FORBIDDEN');
    expect(provider.getState()).toBe('disconnected');
    expect(provider.getKeyBindingMode()).not.toBe('enforced');
  });

  it('0x02 验签失败 → 经 E2EE 0x11 通道发 $/bye{signature-invalid}（不经 relay）+ 断开', async () => {
    const { ControllerCloudProvider } = await loadProvider();
    let errCode: string | undefined;
    const provider = new ControllerCloudProvider(CONFIG, { onError: (_m, code) => (errCode = code) });
    await provider.connect(HOST_DEVICE);
    await flush();
    const dc = FakePeerConnection.instances[0].channel!;
    dc.fireOpen();
    const ctrlPub = decodeHandshakeFrame(dc.lastSent());

    // 模拟 host：用真实临时密钥派生同一会话密钥（dir=0），但发一个**签名无效**的 0x02 帧
    //（id_pub 随意、sig 全 0）。controller 验签失败 → 判 MITM。
    const hostEph = generateEphemeralKeyPair();
    const hostKey = deriveSessionKey(hostEph.privateKey, hostEph.publicKey, ctrlPub);
    const hostSession = new E2eeSession(hostKey, DIR_HOST_TO_CONTROLLER);
    const badIdPub = new Uint8Array(32).fill(0x55);
    const badSig = new Uint8Array(64).fill(0x00);
    const sentBefore = dc.sent.length;
    dc.deliver(encodeSignedHandshakeFrame(hostEph.publicKey, badIdPub, badSig));

    // 断开 + FORBIDDEN。
    expect(errCode).toBe('FORBIDDEN');
    expect(provider.getState()).toBe('disconnected');

    // 断开前 controller 在 DataChannel 上多发了一帧：重组+解密 → 0x11 $/bye{signature-invalid}。
    expect(dc.sent).toHaveLength(sentBefore + 1);
    const byePlain = hostSession.open(unwrapSingle(dc.lastSent()));
    const demuxed = demuxFrame(byePlain);
    expect(demuxed.kind).toBe('json');
    const bye = (demuxed as { kind: 'json'; json: Record<string, unknown> }).json;
    expect(bye.method).toBe('$/bye');
    expect((bye.params as { reason?: string }).reason).toBe(BYE_REASON_SIGNATURE_INVALID);
  });

  it('握手前 sendFrame 静默丢弃（不抛、不发）', async () => {
    const { ControllerCloudProvider } = await loadProvider();
    const provider = new ControllerCloudProvider(CONFIG);
    await provider.connect(HOST_DEVICE);
    await flush();
    const dc = FakePeerConnection.instances[0].channel!;
    dc.fireOpen(); // handshaking，但握手未完成
    const before = dc.sent.length; // 仅握手帧
    expect(() => provider.sendFrame(new Uint8Array([1, 2, 3]))).not.toThrow();
    expect(dc.sent).toHaveLength(before); // 未额外发出
  });

  it('非握手首帧（首字节非 0x01）→ 握手失败 + error + 断开', async () => {
    const { ControllerCloudProvider } = await loadProvider();
    let errCode: string | undefined;
    const provider = new ControllerCloudProvider(CONFIG, {
      onError: (_m, code) => (errCode = code),
    });
    await provider.connect(HOST_DEVICE);
    await flush();
    const dc = FakePeerConnection.instances[0].channel!;
    dc.fireOpen();

    // host 发了一个非法首帧（首字节 0x10，不是握手 0x01）。
    dc.deliver(new Uint8Array([0x10, 0x00, 0x01]));
    expect(errCode).toBe('FORBIDDEN');
    expect(provider.getState()).toBe('disconnected'); // disconnect() 收尾
  });

  it('收到非法解密帧（握手后）→ 丢弃该帧但不断连', async () => {
    const { ControllerCloudProvider } = await loadProvider();
    const received: Uint8Array[] = [];
    let errCode: string | undefined;
    const provider = new ControllerCloudProvider(CONFIG, {
      onFrame: (b) => received.push(b),
      onError: (_m, code) => (errCode = code),
    });
    await provider.connect(HOST_DEVICE);
    await flush();
    const dc = FakePeerConnection.instances[0].channel!;
    dc.fireOpen();
    const ctrlPub = decodeHandshakeFrame(dc.lastSent());
    handshakeAsHost(ctrlPub, dc);
    expect(provider.getState()).toBe('connected');

    // 投递一个无法解密的"业务帧"（随机字节，tag/poly1305 不符）——须带传输层 SINGLE tag
    // 才会进到 open 失败路径（裸坏帧会在重组器层被丢弃，不触发 onError）。
    dc.deliver(wrapSingle(new Uint8Array(40).fill(7)));
    expect(errCode).toBe('FORBIDDEN');
    expect(received).toHaveLength(0);
    expect(provider.getState()).toBe('connected'); // 仍连着
  });

  it('终态 error（NOT_PREMIUM）→ onError(code) + state=error', async () => {
    const { ControllerCloudProvider } = await loadProvider();
    let errCode: string | undefined;
    const provider = new ControllerCloudProvider(CONFIG, { onError: (_m, code) => (errCode = code) });
    await provider.connect(HOST_DEVICE);
    await flush();
    FakeWebSocket.instances[0].deliver({ t: 'error', code: 'NOT_PREMIUM', message: '需要会员' });
    await flush();
    expect(errCode).toBe('NOT_PREMIUM');
    expect(provider.getState()).toBe('error');
  });

  it('被顶替 SUPERSEDED → 静默：不进 error 终态、不向用户报错', async () => {
    const { ControllerCloudProvider } = await loadProvider();
    let errCalled = false;
    const provider = new ControllerCloudProvider(CONFIG, { onError: () => (errCalled = true) });
    await provider.connect(HOST_DEVICE);
    await flush();
    FakeWebSocket.instances[0].deliver({ t: 'error', code: 'SUPERSEDED', message: '被新连接顶替' });
    await flush();
    expect(errCalled).toBe(false);
    expect(provider.getState()).not.toBe('error');
  });

  it('可恢复 error（CONTROLLER_LIMIT_REACHED）→ 不进 error 终态，但调用 onError 上报', async () => {
    const { ControllerCloudProvider } = await loadProvider();
    let errCode: string | undefined;
    const provider = new ControllerCloudProvider(CONFIG, { onError: (_m, code) => (errCode = code) });
    await provider.connect(HOST_DEVICE);
    await flush();
    FakeWebSocket.instances[0].deliver({ t: 'error', code: 'CONTROLLER_LIMIT_REACHED', message: '已达上限' });
    await flush();
    expect(provider.getState()).not.toBe('error');
    expect(errCode).toBe('CONTROLLER_LIMIT_REACHED');
  });

  it('RECOVERABLE_ERROR_CODES / TERMINAL_ERROR_CODES 成员集合（契约 Produces）', async () => {
    const { RECOVERABLE_ERROR_CODES, TERMINAL_ERROR_CODES } = await import('./controllerCloudProvider');
    expect(RECOVERABLE_ERROR_CODES.has('CONTROLLER_LIMIT_REACHED')).toBe(true);
    expect(RECOVERABLE_ERROR_CODES.has('TOO_MANY_CONNECTIONS')).toBe(true);
    expect(TERMINAL_ERROR_CODES.has('CONTROLLER_LIMIT_REACHED')).toBe(false);
    expect(TERMINAL_ERROR_CODES.has('SUPERSEDED')).toBe(false);
  });

  it('connect 幂等：已连接中再次 connect 不新建 PeerConnection', async () => {
    const { ControllerCloudProvider } = await loadProvider();
    const provider = new ControllerCloudProvider(CONFIG);
    await provider.connect(HOST_DEVICE);
    await flush();
    expect(FakePeerConnection.instances).toHaveLength(1);
    await provider.connect(HOST_DEVICE); // connecting 中再次调用
    await flush();
    expect(FakePeerConnection.instances).toHaveLength(1);
  });

  it('disconnect 幂等清理：state=disconnected，关闭 pc/dc/ws', async () => {
    const { ControllerCloudProvider } = await loadProvider();
    const provider = new ControllerCloudProvider(CONFIG);
    await provider.connect(HOST_DEVICE);
    await flush();
    const pc = FakePeerConnection.instances[0];
    const ws = FakeWebSocket.instances[0];

    provider.disconnect();
    expect(provider.getState()).toBe('disconnected');
    expect(pc.connectionState).toBe('closed');
    expect(ws.readyState).toBe(3);
    expect(() => provider.disconnect()).not.toThrow(); // 幂等
  });
});

// ── 断线自动重连（弱网 P1）──────────────────────────────────────────────────────
//
// 验证 provider 断线后真正重连并重新 setState('connected')（=激活 L2 RpcClient 的
// onReconnected 重订阅 + 重连 reject 死代码路径），退避口径与 LAN 一致：
//   • RTC failed 且信令仍在 → ICE restart（同一 pc 重协商，不重建）。
//   • 信令断 + RTC 断 → 整体重建（新 pc + 新 ws）后恢复 connected。
//   • disconnect() 取消待定重连。
//   • 退避延迟落在 base(1s)~+30% 抖动之间。
describe('ControllerCloudProvider 断线自动重连 (P1)', () => {
  beforeEach(() => {
    FakePeerConnection.instances = [];
    FakeWebSocket.instances = [];
    installGlobals();
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  /** host（dir 无关）：经指定 ws 上报匹配公钥 + 经 dc 回握手帧，推进到 connected。 */
  function hostHandshake(dc: FakeDataChannel, ws: FakeWebSocket): void {
    const hostKp = generateEphemeralKeyPair();
    ws.deliver({ t: 'e2ee-pubkey', pubkey: bytesToBase64(hostKp.publicKey) });
    dc.deliver(encodeHandshakeFrame(hostKp.publicKey));
  }

  /** 连上并完成握手到 connected（直接 fireOpen + 握手，跳过 SDP 往返，与既有测试一致）。 */
  async function connectToConnected(onState?: (s: CloudConnectionState) => void) {
    const { ControllerCloudProvider } = await loadProvider();
    const provider = new ControllerCloudProvider(CONFIG, onState ? { onState } : {});
    await provider.connect(HOST_DEVICE);
    await vi.advanceTimersByTimeAsync(0);
    const pc = FakePeerConnection.instances.at(-1)!;
    const dc = pc.channel!;
    dc.fireOpen();
    hostHandshake(dc, FakeWebSocket.instances.at(-1)!);
    pc.connectionState = 'connected';
    pc.onconnectionstatechange?.();
    expect(provider.getState()).toBe('connected');
    return { provider, pc, dc };
  }

  it('RTC failed 且信令仍在 → ICE restart 同 pc 重协商，恢复 connected（不重建 pc）', async () => {
    const { provider, pc } = await connectToConnected();
    const ws = FakeWebSocket.instances[0];
    const offersBefore = ws.sentParsed().filter((m) => m.t === 'offer').length;

    // RTC 失败，信令 WS 仍 OPEN。
    pc.connectionState = 'failed';
    pc.onconnectionstatechange?.();
    expect(provider.getState()).toBe('disconnected'); // connected→disconnected：L2 reject 边沿

    // 退避（≤1.3s）后重连 → ICE restart：同一 pc 发新 offer，未重建 PeerConnection。
    await vi.advanceTimersByTimeAsync(1400);
    expect(FakePeerConnection.instances).toHaveLength(1);
    expect(ws.sentParsed().filter((m) => m.t === 'offer')).toHaveLength(offersBefore + 1);
    expect(provider.getState()).toBe('connecting');

    // ICE 恢复 → connected（E2EE 会话存活，无需重握手）。
    pc.connectionState = 'connected';
    pc.onconnectionstatechange?.();
    expect(provider.getState()).toBe('connected');
  });

  it('信令断 + RTC 失败 → 整体重建（新 pc + 新 ws）后恢复 connected', async () => {
    const { provider, pc } = await connectToConnected();
    // 信令先断（readyState=CLOSED），再 RTC 失败。
    FakeWebSocket.instances[0].close();
    pc.connectionState = 'failed';
    pc.onconnectionstatechange?.();
    expect(provider.getState()).toBe('disconnected');

    await vi.advanceTimersByTimeAsync(1400);
    // 整体重建：新 pc + 新 ws（复用缓存 iceServers，无需再取）。
    expect(FakePeerConnection.instances).toHaveLength(2);
    expect(FakeWebSocket.instances).toHaveLength(2);

    // 驱动新连接握手 → 恢复 connected。
    const pc2 = FakePeerConnection.instances[1];
    const ws2 = FakeWebSocket.instances[1];
    const dc2 = pc2.channel!;
    dc2.fireOpen();
    hostHandshake(dc2, ws2);
    pc2.connectionState = 'connected';
    pc2.onconnectionstatechange?.();
    expect(provider.getState()).toBe('connected');
  });

  it('host leaving invalidates a connected RTC session and rebuilds encryption after backoff', async () => {
    const { provider, pc, dc } = await connectToConnected();
    const ws = FakeWebSocket.instances[0];
    const staleMessage = ws.onmessage!;
    ws.deliver({ t: 'peer-leave', role: 'controller' });
    expect(provider.getState()).toBe('connected');
    ws.deliver({ t: 'peer-leave', role: 'host' });
    await vi.advanceTimersByTimeAsync(0);
    expect(provider.getState()).toBe('disconnected');
    expect(pc.connectionState).toBe('closed');
    expect(dc.readyState).toBe('closed');
    expect(provider.getBindTranscript()).toBeNull();
    await vi.advanceTimersByTimeAsync(1400);
    expect(FakePeerConnection.instances).toHaveLength(2);
    const fresh = FakePeerConnection.instances[1];
    const signal = FakeWebSocket.instances[1];
    staleMessage({ data: JSON.stringify({ t: 'peer-leave', role: 'host' }) });
    signal.deliver({ t: 'welcome', room: 'my-laptop-alice', role: 'controller', peerPresent: true });
    await vi.advanceTimersByTimeAsync(0);
    expect(signal.sentParsed().filter(message => message.t === 'offer')).toHaveLength(1);
    fresh.channel!.fireOpen();
    hostHandshake(fresh.channel!, signal);
    fresh.connectionState = 'connected';
    fresh.onconnectionstatechange?.();
    expect(provider.getState()).toBe('connected');
    provider.disconnect();
  });

  it('disconnect() 取消待定重连，不再重建', async () => {
    const { provider, pc } = await connectToConnected();
    pc.connectionState = 'failed';
    pc.onconnectionstatechange?.();
    expect(provider.getState()).toBe('disconnected');

    provider.disconnect();
    await vi.advanceTimersByTimeAsync(5000);
    expect(FakePeerConnection.instances).toHaveLength(1); // 未重建
    expect(provider.getState()).toBe('disconnected');
  });

  it('退避首次重连延迟落在 base(1s)~+30% 抖动之间', async () => {
    const { provider, pc } = await connectToConnected();
    pc.connectionState = 'failed';
    pc.onconnectionstatechange?.();

    // < base：尚未重连。
    await vi.advanceTimersByTimeAsync(900);
    expect(provider.getState()).toBe('disconnected');

    // 到 1350ms（base + 30% 抖动上界）必已重连（ICE restart → connecting）。
    await vi.advanceTimersByTimeAsync(450);
    expect(provider.getState()).not.toBe('disconnected');
  });
});

// ── 测试辅助：模拟 host（dir=0）完成握手 + 派生同一 key ──────────────────────────

/**
 * 给定 controller 发出的临时公钥与 DataChannel，模拟 host：
 *   - 生成自己的临时密钥对，回 0x01||hostPub 握手帧给 controller；
 *   - 用 dir=0 派生 hostSession（与 controller 的 dir=1 session 同 key、相反方向）。
 */
function handshakeAsHost(
  ctrlPub: Uint8Array,
  dc: FakeDataChannel,
): { hostSession: E2eeSession; hostKp: EphemeralKeyPair } {
  const hostKp = generateEphemeralKeyPair();
  const hostKey = deriveSessionKey(hostKp.privateKey, hostKp.publicKey, ctrlPub);
  const hostSession = new E2eeSession(hostKey, DIR_HOST_TO_CONTROLLER);
  // B3：host 先经**信令旁路**上报与其 DataChannel 握手公钥一致的临时公钥；controller
  // 比对一致 → enforced → connected。（不发此信令则 controller 会等到宽限期才回落。）
  FakeWebSocket.instances[0]?.deliver({ t: 'e2ee-pubkey', pubkey: bytesToBase64(hostKp.publicKey) });
  // host 把自己的握手帧投递给 controller → controller 派生 key、比对绑定、置 connected。
  dc.deliver(encodeHandshakeFrame(hostKp.publicKey));
  return { hostSession, hostKp };
}

/** 便捷：从 DataChannel 的 controller 握手帧推进到 connected（丢弃 hostSession）。 */
function completeHandshakeFromHost(dc: FakeDataChannel): void {
  const ctrlPub = decodeHandshakeFrame(dc.lastSent());
  handshakeAsHost(ctrlPub, dc);
}


// ── WSS relay 兜底（ICE 零候选/未连通 → 同信令 WS relay-open）──────────────────
describe('ControllerCloudProvider WSS relay fallback', () => {
  beforeEach(() => {
    FakePeerConnection.instances = [];
    FakeWebSocket.instances = [];
    installGlobals();
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  function relaySent(ws: FakeWebSocket, t: string): Array<Record<string, unknown>> {
    return ws.sentParsed().filter((m) => m.t === t);
  }

  /** 驱动到 relay-open 已发出（零候选触发），返回 ws/pc。 */
  async function connectToRelayOpen(onTransport?: (info: unknown) => void) {
    const { ControllerCloudProvider } = await loadProvider();
    const received: Uint8Array[] = [];
    const errors: Array<[string, string | undefined]> = [];
    const provider = new ControllerCloudProvider(
      { ...CONFIG, onTransport: onTransport as never },
      { onFrame: (b) => received.push(b), onError: (m, c) => errors.push([m, c]) },
    );
    await provider.connect(HOST_DEVICE);
    // microtask flush（fake timers 下 setTimeout 版 flush 会挂死）
    for (let i = 0; i < 5; i++) await Promise.resolve();
    const pc = FakePeerConnection.instances[0];
    const ws = FakeWebSocket.instances[0];
    ws.deliver({ t: 'peer-join', role: 'host' });
    for (let i = 0; i < 5; i++) await Promise.resolve();
    expect(relaySent(ws, 'relay-open')).toHaveLength(0);
    // gathering 完成且本地零候选 → 立即 relay-open，不进 error 态。
    pc.onicecandidate?.({ candidate: null });
    return { provider, pc, ws, received, errors };
  }

  /** ack + host 握手（relay-data seq0 双向）推进到 connected，返回 host session。 */
  function ackAndHandshake(
    ws: FakeWebSocket,
    caps: Record<string, boolean> = { 'e2ee-v1': true },
    cid = 'cid-1',
  ): { hostSession: E2eeSession } {
    ws.deliver({ t: 'relay-open-ack', cid, v: 1, caps });
    const data = relaySent(ws, 'relay-data');
    expect(data).toHaveLength(1);
    expect(data[0].seq).toBe(0);
    expect(data[0].cid).toBe(cid);
    const handshake = base64ToBytes(data[0].data as string)!;
    expect(handshake[0]).toBe(0x01);
    const ctrlPub = decodeHandshakeFrame(handshake);
    // e2ee-pubkey 信令旁路照旧发出。
    expect(ws.sentParsed().filter((m) => m.t === 'e2ee-pubkey')).toHaveLength(1);
    const hostKp = generateEphemeralKeyPair();
    const hostKey = deriveSessionKey(hostKp.privateKey, hostKp.publicKey, ctrlPub);
    const hostSession = new E2eeSession(hostKey, DIR_HOST_TO_CONTROLLER);
    ws.deliver({ t: 'e2ee-pubkey', pubkey: bytesToBase64(hostKp.publicKey) });
    ws.deliver({
      t: 'relay-data', cid, seq: 0,
      data: bytesToBase64(encodeHandshakeFrame(hostKp.publicKey)),
    });
    return { hostSession };
  }

  it('零本地 candidate → 立即 relay-open 兜底，握手与 echo 帧经 relay 往返（mux）', async () => {
    const { provider, pc, ws, received } = await connectToRelayOpen();
    const opens = relaySent(ws, 'relay-open');
    expect(opens).toHaveLength(1);
    expect(opens[0].v).toBe(1);
    expect(opens[0].caps).toEqual({ 'terminal-bare': true, 'e2ee-v1': true });
    expect(provider.getState()).toBe('connecting'); // 不进 error 态
    expect(provider.getTransportInfo()).toMatchObject({ transport: 'wss-relay', mode: 'mux' });
    expect(provider.relayCounters.fallbacks).toBe(1);
    expect(pc.connectionState).toBe('closed'); // WebRTC 已拆

    const { hostSession } = ackAndHandshake(ws);
    expect(provider.getState()).toBe('connected');
    expect(provider.getKeyBindingMode()).toBe('enforced');

    // controller → host：mux 明文 seal 后经 relay-data seq1。
    const ctrlPlain = new TextEncoder().encode('\x11{"jsonrpc":"2.0","id":1}');
    provider.sendFrame(ctrlPlain);
    const out = relaySent(ws, 'relay-data').at(-1)!;
    expect(out.seq).toBe(1);
    expect(hostSession.open(unwrapSingle(base64ToBytes(out.data as string)!))).toEqual(ctrlPlain);

    // host → controller：relay-data seq1 → onFrame 明文 + 累计 relay-ack。
    const hostPlain = new TextEncoder().encode('\x11{"jsonrpc":"2.0","method":"$/hello"}');
    ws.deliver({
      t: 'relay-data', cid: 'cid-1', seq: 1,
      data: bytesToBase64(wrapSingle(hostSession.seal(hostPlain))),
    });
    expect(received).toEqual([hostPlain]);
    // ack 口径（TCP 式）：已连续收到 seq0(握手)+seq1 → ack=下一个期望 seq=2。
    expect(relaySent(ws, 'relay-ack').at(-1)).toMatchObject({ cid: 'cid-1', ack: 2 });
    provider.disconnect();
    // disconnect 尽力发 relay-close。
    expect(relaySent(ws, 'relay-close').at(-1)).toMatchObject({ cid: 'cid-1' });
  });

  it('ICE 12s 未连通 → 自动 relay-open；此前不切、正常 WebRTC 路径不受影响', async () => {
    vi.useFakeTimers();
    const { ControllerCloudProvider } = await loadProvider();
    const provider = new ControllerCloudProvider(CONFIG);
    await provider.connect(HOST_DEVICE);
    await vi.advanceTimersByTimeAsync(0);
    const ws = FakeWebSocket.instances[0];
    ws.deliver({ t: 'peer-join', role: 'host' });
    await vi.advanceTimersByTimeAsync(0);
    ws.deliver({ t: 'answer', sdp: 'host-answer' });
    await vi.advanceTimersByTimeAsync(11_999);
    expect(relaySent(ws, 'relay-open')).toHaveLength(0);
    await vi.advanceTimersByTimeAsync(1);
    expect(relaySent(ws, 'relay-open')).toHaveLength(1);
    expect(provider.getState()).toBe('connecting');
    ackAndHandshake(ws);
    expect(provider.getState()).toBe('connected');
    provider.disconnect();
  });

  it('可靠层：入站乱序去重按序交付；出站未 ack 超 1s 重传、ack 后停', async () => {
    vi.useFakeTimers();
    const { provider, ws, received } = await connectToRelayOpen();
    const { hostSession } = ackAndHandshake(ws);
    expect(provider.getState()).toBe('connected');

    const plainA = new TextEncoder().encode('\x11{"n":"a"}');
    const plainB = new TextEncoder().encode('\x11{"n":"b"}');
    const wireA = wrapSingle(hostSession.seal(plainA));
    const wireB = wrapSingle(hostSession.seal(plainB));
    // B(seq2) 先到：不交付，累计 ack 停在下一个期望 seq=1（仅握手 seq0 已连续收到）。
    ws.deliver({ t: 'relay-data', cid: 'cid-1', seq: 2, data: bytesToBase64(wireB) });
    expect(received).toHaveLength(0);
    expect(relaySent(ws, 'relay-ack').at(-1)).toMatchObject({ ack: 1 });
    // A(seq1) 到达：A、B 按序交付，下一个期望 seq=3 → ack=3。
    ws.deliver({ t: 'relay-data', cid: 'cid-1', seq: 1, data: bytesToBase64(wireA) });
    expect(received).toEqual([plainA, plainB]);
    expect(relaySent(ws, 'relay-ack').at(-1)).toMatchObject({ ack: 3 });
    // A 重复到达（模拟对端重传）：去重不重复交付，重发累计 ack。
    ws.deliver({ t: 'relay-data', cid: 'cid-1', seq: 1, data: bytesToBase64(wireA) });
    expect(received).toHaveLength(2);
    expect(relaySent(ws, 'relay-ack').at(-1)).toMatchObject({ ack: 3 });

    // 出站：sendFrame 后不 ack，1s 后同 seq 重传；ack 后不再重传。
    provider.sendFrame(new TextEncoder().encode('\x11{"id":9}'));
    const seqOf = () => relaySent(ws, 'relay-data').filter((m) => m.seq === 1).length;
    expect(seqOf()).toBe(1);
    await vi.advanceTimersByTimeAsync(1_300);
    expect(seqOf()).toBe(2);
    // 部分 ack（口径核对）：ack=1 只释放 seq<1（握手 seq0），seq1 仍未 ack → 继续重传。
    ws.deliver({ t: 'relay-ack', cid: 'cid-1', ack: 1 });
    await vi.advanceTimersByTimeAsync(1_300);
    expect(seqOf()).toBe(3);
    // ack=2（下一个期望 seq）释放 seq1 → 停重传。
    ws.deliver({ t: 'relay-ack', cid: 'cid-1', ack: 2 });
    await vi.advanceTimersByTimeAsync(2_000);
    expect(seqOf()).toBe(3);
    provider.disconnect();
  });

  it('relay-close unauthorized → error 终态 FORBIDDEN，不重连', async () => {
    const { provider, ws, errors } = await connectToRelayOpen();
    ws.deliver({ t: 'relay-close', reason: 'unauthorized' });
    expect(provider.getState()).toBe('error');
    expect(errors.at(-1)?.[1]).toBe('FORBIDDEN');
    provider.disconnect();
  });

  it('ack caps 含 terminal-bare → 暴露 mode/caps，明文裸字节进出（不做 mux）', async () => {
    const transports: Array<Record<string, unknown>> = [];
    const { provider, ws, received } = await connectToRelayOpen((info) =>
      transports.push(info as Record<string, unknown>),
    );
    const { hostSession } = ackAndHandshake(ws, { 'terminal-bare': true, 'e2ee-v1': true });
    expect(provider.getState()).toBe('connected');
    expect(provider.getTransportInfo()).toMatchObject({
      transport: 'wss-relay', mode: 'terminal-bare',
    });
    expect(provider.getCaps()).toContain('terminal-bare');
    expect(transports.at(-1)).toMatchObject({ mode: 'terminal-bare' });

    // 裸字节出：无 mux 前缀，host 解密即原文。
    const rawOut = new Uint8Array([0x1b, 0x5b, 0x41]); // ESC [ A
    provider.sendFrame(rawOut);
    const out = relaySent(ws, 'relay-data').at(-1)!;
    expect(hostSession.open(unwrapSingle(base64ToBytes(out.data as string)!))).toEqual(rawOut);
    // 裸字节入：onFrame 原样上抛。
    const rawIn = new TextEncoder().encode('hello\r\n');
    ws.deliver({
      t: 'relay-data', cid: 'cid-1', seq: 1,
      data: bytesToBase64(wrapSingle(hostSession.seal(rawIn))),
    });
    expect(received).toEqual([rawIn]);
    provider.disconnect();
  });

  it('relay 已连接后 relay-close（非未授权）→ 退避重连整体重建', async () => {
    vi.useFakeTimers();
    const { provider, ws } = await connectToRelayOpen();
    ackAndHandshake(ws);
    expect(provider.getState()).toBe('connected');
    ws.deliver({ t: 'relay-close', cid: 'cid-1', reason: 'host-closed' });
    expect(provider.getState()).toBe('disconnected');
    await vi.advanceTimersByTimeAsync(1_400);
    // 整体重建：新 pc + 新 ws，先试 WebRTC。
    expect(FakePeerConnection.instances).toHaveLength(2);
    expect(FakeWebSocket.instances).toHaveLength(2);
    expect(provider.getTransportInfo().transport).toBe('webrtc');
    provider.disconnect();
  });
});

describe('ControllerCloudProvider additional failure boundaries', () => {
  beforeEach(() => {
    FakePeerConnection.instances = [];
    FakeWebSocket.instances = [];
    installGlobals();
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('fails closed for ICE lookup and signaling construction errors', async () => {
    const api = await import('./apiClient');
    vi.mocked(api.getIceServers).mockRejectedValueOnce(new Error('ice unavailable'));
    const errors: Array<[string, string | undefined]> = [];
    const { ControllerCloudProvider } = await loadProvider();
    const failedIce = new ControllerCloudProvider(CONFIG, {
      onError: (message, code) => errors.push([message, code]),
    });
    await failedIce.connect(HOST_DEVICE);
    expect(failedIce.getState()).toBe('error');
    expect(errors.at(-1)).toEqual(['ice unavailable', 'NETWORK']);

    vi.mocked(api.getIceServers).mockResolvedValueOnce({ iceServers: [] });
    vi.stubGlobal('WebSocket', class {
      constructor() { throw new Error('signaling unavailable'); }
    });
    const failedSignal = new ControllerCloudProvider(CONFIG, {
      onError: (message, code) => errors.push([message, code]),
    });
    await failedSignal.connect(HOST_DEVICE);
    expect(failedSignal.getState()).toBe('error');
    expect(errors.at(-1)).toEqual(['signaling unavailable', 'NETWORK']);
  });

  it('contains malformed signaling, answer failures, and recoverable errors', async () => {
    const errors: Array<[string, string | undefined]> = [];
    const { ControllerCloudProvider } = await loadProvider();
    const provider = new ControllerCloudProvider(CONFIG, {
      onError: (message, code) => errors.push([message, code]),
    });
    await provider.connect(HOST_DEVICE);
    await flush();
    const ws = FakeWebSocket.instances[0];
    const pc = FakePeerConnection.instances[0];
    ws.deliver({ t: 'not-a-signal' });
    pc.addIceCandidate = vi.fn(async () => { throw new Error('candidate rejected'); });
    ws.deliver({ t: 'ice', candidate: { candidate: 'bad' } });
    await flush();
    expect(provider.getState()).toBe('connecting');

    ws.deliver({ t: 'error', message: 'temporary', code: 'TRANSIENT' });
    expect(errors.at(-1)).toEqual(['temporary', 'TRANSIENT']);
    ws.deliver({ t: 'peer-leave', role: 'host' });
    await flush();
    expect(provider.getState()).toBe('error');
    expect(errors.at(-1)).toEqual(expect.arrayContaining(['NETWORK']));
    provider.disconnect();

    const answerProvider = new ControllerCloudProvider(CONFIG, {
      onError: (message, code) => errors.push([message, code]),
    });
    await answerProvider.connect(HOST_DEVICE);
    await flush();
    const answerWs = FakeWebSocket.instances.at(-1)!;
    const answerPc = FakePeerConnection.instances.at(-1)!;
    answerPc.setRemoteDescription = vi.fn(async () => { throw new Error('bad answer'); });
    answerWs.deliver({ t: 'answer', sdp: 'bad' });
    await flush();
    expect(answerProvider.getState()).toBe('error');
    expect(errors.at(-1)).toEqual(['bad answer', 'INTERNAL']);
  });

  it('covers signaling error/close, offer failure, and pane-lane teardown', async () => {
    const errors: Array<[string, string | undefined]> = [];
    const { ControllerCloudProvider } = await loadProvider();
    const provider = new ControllerCloudProvider(CONFIG, {
      onError: (message, code) => errors.push([message, code]),
    });
    await provider.connect(HOST_DEVICE);
    await flush();
    const ws = FakeWebSocket.instances[0];
    ws.onerror?.();
    expect(errors.at(-1)).toEqual(['信令 WebSocket 错误', 'NETWORK']);
    (ws.onclose as unknown as (ev: { code: number; reason: string; wasClean: boolean }) => void)({
      code: 1006, reason: 'network', wasClean: false,
    });
    expect(provider.getState()).toBe('disconnected');
    provider.disconnect();

    const failedErrors: Array<[string, string | undefined]> = [];
    const failed = new ControllerCloudProvider(CONFIG, {
      onError: (message, code) => failedErrors.push([message, code]),
    });
    await failed.connect(HOST_DEVICE);
    await flush();
    const failedPc = FakePeerConnection.instances.at(-1)!;
    failedPc.createOffer = vi.fn(async () => { throw new Error('offer unavailable'); });
    FakeWebSocket.instances.at(-1)!.deliver({ t: 'welcome', room: 'room', role: 'controller', peerPresent: true });
    await flush();
    expect(failed.getState()).toBe('error');
    expect(failedErrors.at(-1)).toEqual(['offer unavailable', 'INTERNAL']);
    failed.disconnect();

    // An authenticated pane channel closing must clear the pane lane and fall back to control.
    const paneProvider = new ControllerCloudProvider(CONFIG);
    await paneProvider.connect(HOST_DEVICE);
    await flush();
    const panePc = FakePeerConnection.instances.at(-1)!;
    const paneDc = panePc.paneChannel!;
    paneDc.fireOpen();
    const ctrlDc = panePc.channel!;
    ctrlDc.fireOpen();
    const hostKp = generateEphemeralKeyPair();
    FakeWebSocket.instances.at(-1)!.deliver({ t: 'e2ee-pubkey', pubkey: bytesToBase64(hostKp.publicKey) });
    ctrlDc.deliver(encodeHandshakeFrame(hostKp.publicKey));
    await flush();
    expect(paneProvider.getState()).toBe('connected');
    paneDc.onclose?.();
    paneProvider.sendFrame(new Uint8Array([0x10, 0x01]));
    expect(ctrlDc.sent.length).toBeGreaterThan(1);
    ctrlDc.onmessage?.({ data: new Uint8Array([0xff]) });
    paneProvider.disconnect();
  });

  it('falls back to relay-trust after the binding grace window', async () => {
    vi.useFakeTimers();
    try {
      const { ControllerCloudProvider } = await loadProvider();
      const provider = new ControllerCloudProvider(CONFIG);
      await provider.connect(HOST_DEVICE);
      await vi.advanceTimersByTimeAsync(0);
      const dc = FakePeerConnection.instances[0].channel!;
      dc.fireOpen();
      const ctrlPub = decodeHandshakeFrame(dc.lastSent());
      const hostKp = generateEphemeralKeyPair();
      dc.deliver(encodeHandshakeFrame(hostKp.publicKey));
      await vi.advanceTimersByTimeAsync(0);
      await vi.advanceTimersByTimeAsync(4_000);
      expect(provider.getState()).toBe('connected');
      expect(provider.getKeyBindingMode()).toBe('relay-trust');
      expect(provider.bindingCounters.relayTrust).toBe(1);
      expect(ctrlPub).toHaveLength(32);
      provider.disconnect();
    } finally {
      vi.useRealTimers();
    }
  });
});
