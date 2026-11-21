// archive/spa/src/lib/transport/remote/lanWsAdapter.ts
//
// L1 ChannelTransport adapter for the LAN WebSocket leg. Wraps the existing,
// production-proven `RemoteConnection` (archive/spa/src/remote/lib/wsRemote.ts) so the
// desktop SPA's bridge can ride it through the L2 RpcClient — with ZERO change
// to the LAN wire protocol the host (archive/src-tauri/src/remote/server.rs) speaks.
//
// Translation boundary (this is the whole point of keeping it in L1):
//   • L2 emits JSON-RPC 2.0 envelopes. The current LAN host predates JSON-RPC
//     and speaks the legacy `{type:'invoke-request', cmd, args, _reqId}` /
//     `{type:'invoke-result', _reqId, _result|_error}` envelope plus control
//     messages like `use-global-workspace`. So this adapter:
//       outbound:  JSON-RPC request `{jsonrpc,id,method,params}`
//                    → legacy `{type:'invoke-request', cmd:method, args:params, _reqId:id}`
//                  JSON-RPC notification `{jsonrpc,method,params}` (no id)
//                    → legacy control frame `{type:method, ...params}`
//                  `$/cancel` → legacy `{type:'cancel', _reqId:<target>}` (host
//                    may ignore it today; harmless and forward-compatible)
//       inbound:   legacy `{type:'invoke-result', _reqId, _result|_error}`
//                    → JSON-RPC response `{jsonrpc,id,result|error}`
//                  any other text frame → passed through verbatim as a control
//                    frame (callers that want raw host pushes still see them).
//   • PTY bytes ride RemoteConnection.onRawBytes untouched → onPaneBytes.
//
// When S3 lands a JSON-RPC-native LAN host, this translation collapses to a
// pass-through; L2 and the bridge never change. Behavior on the wire today is
// byte-for-byte identical to the pre-refactor bridge.

import { RemoteConnection, type ConnectionState } from './wsRemote';
import { JSON_RPC_ERRORS, isJsonRpcNotification, makeError } from './jsonRpc';
import { unknownText } from './unknownText';
import {
  type AuthListener,
  type AuthState,
  type ChannelTransport,
  type ControlFrame,
  type ControlListener,
  type JsonRpcId,
  type OutboundFrame,
  type PaneBytesListener,
  type StateListener,
  type TransportState,
  type Unsubscribe,
} from './types';

function mapState(s: ConnectionState): TransportState {
  // RemoteConnection has no distinct `reconnecting`; its reconnect path goes
  // through `connecting`. We surface `connecting` as-is — L2 only rejects
  // in-flight on a `connected → (reconnecting|disconnected|error)` edge, and
  // RemoteConnection emits `disconnected`/`error` on a drop, so the reject
  // semantics still fire correctly.
  return s;
}

// Module-local (deliberately NOT exported: adding an export would change the
// unit's public interface contract). Narrows unknown JSON-RPC params.
function isStringRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

export class LanWsAdapter implements ChannelTransport {
  private readonly conn: RemoteConnection;
  private readonly controlListeners = new Set<ControlListener>();
  private readonly paneListeners = new Set<PaneBytesListener>();
  private readonly stateListeners = new Set<StateListener>();
  private readonly authListeners = new Set<AuthListener>();
  // Last emitted authState, for edge-deduped `onAuthChange` fan-out. On the LAN
  // leg auth tracks the socket: `connected` ⇒ authorized (token already verified
  // at the WS upgrade), anything else ⇒ pending.
  private lastAuth: AuthState;
  private detachers: Unsubscribe[] = [];
  // §S3 negotiated upgrade: starts in legacy-translation mode so requests ride
  // the old `invoke-request`/`invoke-result` envelope (byte-for-byte unchanged).
  // `$/`-control methods (`$/hello`, `$/cancel`) ALWAYS pass through as native
  // JSON-RPC so the host's JSON-RPC leg handles them. When the host's `$/hello`
  // reply confirms it speaks JSON-RPC natively, we flip to `jsonRpcNative` and
  // pass ALL frames through untouched — so invoke errors then carry the full
  // `{code,message,data}` (the D-GM-2 fix on the LAN leg). A host that never
  // replies to `$/hello` (old build) keeps the legacy translation forever.
  private jsonRpcNative = false;

  constructor(conn: RemoteConnection) {
    this.conn = conn;
    this.lastAuth = this.deriveAuth(mapState(conn.state()));
    this.detachers.push(
      conn.onMessage((msg) => this.handleInbound(msg as ControlFrame)),
      conn.onRawBytes((pane, bytes) => this.emitPaneBytes(
        typeof pane === 'string' ? pane : pane.paneId,
        bytes,
      )),
      conn.onStateChange((s: ConnectionState) => this.handleConnState(s)),
    );
    // Single upstream state subscription fans out to BOTH state and auth
    // listeners (mirrors CloudWebrtcAdapter). Owning our own listener Sets means
    // several consumers (L2 RpcClient + the UI) can subscribe independently
    // rather than clobbering one upstream slot.
  }

  /** LAN auth derivation: `connected` ⇒ authorized (token verified at upgrade),
   *  else pending. The LAN leg has no in-band deny/lockout, so `denied` never
   *  occurs — a bad token fails the WS upgrade and surfaces as error/disconnected. */
  private deriveAuth(s: TransportState): AuthState {
    return s === 'connected' ? 'authorized' : 'pending';
  }

  /** Upstream state event → state listeners (verbatim) + edge-deduped auth. */
  private handleConnState(s: ConnectionState): void {
    const mapped = mapState(s);
    for (const cb of this.stateListeners) {
      try {
        cb(mapped);
      } catch (e) {
        console.error('[lanWsAdapter] state listener threw', e);
      }
    }
    const auth = this.deriveAuth(mapped);
    if (auth !== this.lastAuth) {
      this.lastAuth = auth;
      for (const cb of this.authListeners) {
        try {
          cb(auth);
        } catch (e) {
          console.error('[lanWsAdapter] auth listener threw', e);
        }
      }
    }
  }

  /** Expose the wrapped connection for boot code that still drives it directly
   *  (auth handshake, theme cache). Adapter owns translation, not lifecycle. */
  get connection(): RemoteConnection {
    return this.conn;
  }

  // ── L1: control channel ─────────────────────────────────────────────────────
  sendControl(frame: OutboundFrame): void {
    // v9-16 desktop output parity (CHG-032): a `subscribe-pane` notification
    // MUST establish the pane registration (`paneKeysById`) that binary PTY
    // dispatch requires. Route it through `RemoteConnection.subscribePane` —
    // the exact function the mobile path uses — which registers AND sends the
    // identical `{type:'subscribe-pane', paneId, workspaceId, …}` wire message,
    // so exactly one frame goes out (no double subscribe). Requests carrying an
    // `id` are never intercepted: `subscribePane` sends no response and would
    // hang the caller.
    if (isJsonRpcNotification(frame as ControlFrame)) {
      const notification = frame as { method?: unknown; params?: unknown };
      const { method, params } = notification;
      if (method === 'subscribe-pane' && isStringRecord(params)) {
        const paneId = typeof params.paneId === 'string' ? params.paneId : '';
        const workspaceId = typeof params.workspaceId === 'string' ? params.workspaceId : '';
        if (paneId && workspaceId) {
          this.conn.subscribePane(
            { paneId, workspaceId },
            {
              ...(typeof params.resume === 'boolean' ? { resume: params.resume } : {}),
              ...(typeof params.sinceSeq === 'number' ? { sinceSeq: params.sinceSeq } : {}),
              ...(typeof params.active === 'boolean' ? { active: params.active } : {}),
              ...(typeof params.activationId === 'number' ? { activationId: params.activationId } : {}),
            },
          );
          return;
        }
        // Malformed (missing ids): fall through to the legacy bare send,
        // preserving today's behavior (the host ignores it the same way).
      }
      // Symmetric cleanup: drop the local dispatch registration for an explicit
      // unsubscribe, then forward the frame untouched — today's wire behavior is
      // preserved (KernelHost ignores it; a future host may honor it).
      if (method === 'unsubscribe-pane' && isStringRecord(params)) {
        const paneId = typeof params.paneId === 'string' ? params.paneId : '';
        const workspaceId = typeof params.workspaceId === 'string' ? params.workspaceId : '';
        if (paneId && workspaceId) this.conn.unregisterPane({ paneId, workspaceId });
      }
    }
    this.conn.send(this.toWire(frame as ControlFrame));
  }

  onControl(cb: ControlListener): Unsubscribe {
    this.controlListeners.add(cb);
    return () => this.controlListeners.delete(cb);
  }

  // ── L1: pane bytes ──────────────────────────────────────────────────────────
  sendPaneBytes(_paneId: string, _bytes: Uint8Array): void {
    // The LAN leg never originates pane bytes from the client (PTY input rides a
    // `stdin` control message via the host). Kept for interface symmetry.
  }

  onPaneBytes(cb: PaneBytesListener): Unsubscribe {
    this.paneListeners.add(cb);
    return () => this.paneListeners.delete(cb);
  }

  onTerminalFrame(cb: (bytes: Uint8Array) => void): Unsubscribe {
    return this.conn.onTerminalFrame(cb);
  }

  // ── L1: lifecycle ───────────────────────────────────────────────────────────
  connect(): void {
    // RemoteConnection.connect(host, port, auth) is driven by the web-remote
    // boot (it owns host/port/token + the TOTP handshake). The adapter wraps an
    // already-connecting/connected RemoteConnection, so this is a no-op.
  }

  close(): void {
    this.conn.disconnect();
  }

  state(): TransportState {
    return mapState(this.conn.state());
  }

  onStateChange(cb: StateListener): Unsubscribe {
    this.stateListeners.add(cb);
    return () => this.stateListeners.delete(cb);
  }

  // ── L1: auth readiness (FIX-4) ──────────────────────────────────────────────
  authState(): AuthState {
    return this.deriveAuth(mapState(this.conn.state()));
  }

  onAuthChange(cb: AuthListener): Unsubscribe {
    this.authListeners.add(cb);
    return () => this.authListeners.delete(cb);
  }

  // ── translation ─────────────────────────────────────────────────────────────
  /** JSON-RPC (or already-legacy) frame → the wire object the host reads.
   *
   *  - A `$/`-control method (`$/hello`, `$/cancel`) is ALWAYS sent natively so
   *    the host's JSON-RPC leg handles it (the legacy leg has no concept of it).
   *  - Once `jsonRpcNative` (host confirmed JSON-RPC via its `$/hello` reply),
   *    EVERY JSON-RPC frame is sent natively → invoke errors carry full
   *    `{code,message,data}`.
   *  - Otherwise an invoke request/notification is translated to the legacy
   *    `invoke-request` / flat control frame (byte-for-byte unchanged). */
  private toWire(frame: ControlFrame): ControlFrame {
    if (frame.jsonrpc !== '2.0') return frame; // already a legacy control frame

    const { method } = frame as { method?: string };
    // `$/`-control + post-negotiation: forward the JSON-RPC envelope verbatim.
    if ((typeof method === 'string' && method.startsWith('$/')) || this.jsonRpcNative) {
      return frame;
    }

    const { id, params } = frame as {
      id?: JsonRpcId;
      params?: unknown;
    };
    // ($/-control methods, incl. `$/cancel`, already returned natively above.)

    // Request (has id + method) → invoke-request.
    if (typeof method === 'string' && id !== undefined) {
      return {
        type: 'invoke-request',
        cmd: method,
        args: (params as Record<string, unknown>) ?? {},
        _reqId: id,
      };
    }

    // Notification (method, no id).
    if (typeof method === 'string') {
      // Spread params so legacy control messages keep their flat shape
      // (e.g. `{type:'use-global-workspace'}`, `{type:'subscribe-pane', paneId}`).
      const flat = (params as Record<string, unknown> | undefined) ?? {};
      return { type: method, ...flat };
    }

    return frame;
  }

  /** Inbound frame → control frame for L2.
   *
   *  Three shapes can arrive:
   *    1. A native JSON-RPC frame (`jsonrpc:"2.0"`) — the S3 host's JSON-RPC leg
   *       (responses with `{code,message,data}` errors, `$/hello`/`$/bye`
   *       notifications). PASS THROUGH VERBATIM so the structured error reaches
   *       L2's `RpcRemoteError` intact (this is the D-GM-2 fix on the client
   *       side: no re-wrapping, full code/data preserved).
   *    2. A legacy `invoke-result` (older host, or any host replying to a frame
   *       we sent as legacy invoke-request) — translate to a JSON-RPC response.
   *       The legacy `_error` is a bare string, so it still degrades to
   *       INTERNAL_ERROR here; that is the unavoidable legacy-leg limit and is
   *       why the host JSON-RPC leg exists. Paired anchor:
   *       server.rs `core_result_to_envelope`.
   *    3. A generic host push (`{type:'event', …}`) — pass through verbatim.
   */
  private handleInbound(msg: ControlFrame): void {
    // (1) Native JSON-RPC frame from the S3 host — forward untouched.
    if (msg.jsonrpc === '2.0') {
      // The host's `$/hello` reply proves it speaks JSON-RPC natively → upgrade
      // so subsequent invoke requests ride the native envelope (full error
      // code/data). `$/bye` (version mismatch) does NOT upgrade.
      if (msg.method === '$/hello') {
        this.jsonRpcNative = true;
      }
      this.emitControl(msg);
      return;
    }
    // (2) Legacy invoke-result → JSON-RPC response.
    if (msg.type === 'invoke-result' && (typeof msg._reqId === 'number' || typeof msg._reqId === 'string')) {
      const id = msg._reqId as JsonRpcId;
      const frame: ControlFrame =
        msg._error !== undefined && msg._error !== null
          ? {
              jsonrpc: '2.0',
              id,
              error: makeError(JSON_RPC_ERRORS.INTERNAL_ERROR, unknownText(msg._error, 'remote error')),
            }
          : { jsonrpc: '2.0', id, result: msg._result ?? null };
      this.emitControl(frame);
      return;
    }
    // (3) Generic host push (`{type:'event', name, payload}` etc.) → pass through
    // so callers that translate these (the bridge) still receive them verbatim.
    this.emitControl(msg);
  }

  private emitControl(frame: ControlFrame): void {
    for (const cb of this.controlListeners) {
      try {
        cb(frame);
      } catch (e) {
        console.error('[lanWsAdapter] control listener threw', e);
      }
    }
  }

  private emitPaneBytes(paneId: string, bytes: Uint8Array): void {
    for (const cb of this.paneListeners) {
      try {
        cb(paneId, bytes);
      } catch (e) {
        console.error('[lanWsAdapter] pane-bytes listener threw', e);
      }
    }
  }

  /** Detach all RemoteConnection listeners (does not disconnect the socket). */
  dispose(): void {
    for (const d of this.detachers) d();
    this.detachers = [];
    this.controlListeners.clear();
    this.paneListeners.clear();
    this.stateListeners.clear();
    this.authListeners.clear();
  }
}

/** Factory matching the boot path: wrap an authenticated RemoteConnection. */
export function createLanWsTransport(conn: RemoteConnection): LanWsAdapter {
  return new LanWsAdapter(conn);
}
