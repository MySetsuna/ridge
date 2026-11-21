import terminalHello from '../cloud/signaling/fixtures/terminal/hello.json';
// archive/spa/src/lib/transport/remote/rpcClient.ts
//
// L2 shared RPC client (handoff plan §5.3, D7). Written ONCE and runs on any L1
// ChannelTransport's control channel — adapters never re-implement correlation.
//
// Responsibilities:
//   • request(method, params) → Promise, correlated by a JSON-RPC `id`.
//   • per-request timeout (rejects with RpcTimeoutError).
//   • cancel(id) / AbortSignal → sends `$/cancel` + rejects (RpcCancelledError).
//   • subscriptions: register intent so the bridge can re-subscribe on reconnect.
//   • reconnect: on `reconnecting`, ALL in-flight requests reject
//     (RpcReconnectError) — never silently replayed; on `connected` again it
//     re-runs the registered resync hooks (re-subscribe panes + re-pull D10
//     snapshots).  D9 handshake is consumed via onControl notifications.
//
// L2 is pure JSON-RPC: it emits envelopes through sendControl and parses
// responses/notifications from onControl. Wire translation for legacy hosts
// lives in the L1 adapter (see lanWsAdapter.ts), keeping this layer reusable
// across LAN-WS and cloud-WebRTC.

import {
  buildNotification,
  buildRequest,
  isErrorResponse,
  isJsonRpcNotification,
  isJsonRpcResponse,
} from './jsonRpc';
import {
  CANCEL_METHOD,
  RpcCancelledError,
  RpcQueueFullError,
  RpcReconnectError,
  RpcRemoteError,
  RpcTimeoutError,
  type AuthState,
  type ChannelTransport,
  type ControlFrame,
  type JsonRpcId,
  type RpcRequestOptions,
  type TransportState,
  type Unsubscribe,
} from './types';

const DEFAULT_TIMEOUT_MS = 20_000;
export const DEFAULT_MAX_IN_FLIGHT = 256;

/** D9 handshake method name (contract §7.3). */
export const HELLO_METHOD = '$/hello';
/** D9 teardown method name (contract §7.3): no common protocol version. */
export const BYE_METHOD = '$/bye';
/** Protocol version this client implements (D9). */
export const CLIENT_PROTOCOL_VERSION = 1;
export const TERMINAL_PROTOCOL_VERSION = terminalHello.protocolVersion;
/** Capabilities this client (controller SPA) can drive (contract §7.3). */
export const CLIENT_CAPABILITIES = [
  'pane',
  'invoke',
  'fs',
  'git',
  'search',
  'workspace',
  'theme',
  'teammate',
] as const;

/** Result of the D9 `$/hello` negotiation, surfaced to the bridge so it can
 *  grey out panels for capabilities the host does not serve. */
export interface NegotiatedProtocol {
  /** Highest common protocol version the host agreed to. */
  protocolVersion: number;
  terminalProtocolVersion: number;
  /** Capability intersection (host ∩ client). Panels outside this are hidden. */
  capabilities: Set<string>;
  /** True if the host sent `$/bye` (version mismatch) — the SPA should prompt
   *  the user to upgrade. */
  rejected: boolean;
  /** Reason supplied with `$/bye`, if any. */
  reason?: string;
}

interface Pending {
  method: string;
  scope?: string;
  resolve: (v: unknown) => void;
  reject: (e: Error) => void;
  timer: ReturnType<typeof setTimeout> | null;
  signal?: AbortSignal;
  onAbort?: () => void;
}

/** A notification handler keyed by method name (host → client pushes). */
export type NotificationHandler = (params: unknown) => void;

/** A resync hook run after a reconnect completes (re-subscribe + re-pull). */
export type ResyncHook = () => void;

export interface RpcClientOptions {
  /** Default per-request timeout (ms). */
  defaultTimeoutMs?: number;
  /** Hard cap for requests awaiting a response. Excess work fails before wire send. */
  maxInFlight?: number;
  /** Optional id factory (e.g. for deterministic tests). Default: incrementing. */
  nextId?: () => JsonRpcId;
}

export interface RpcDiagnostics {
  inFlight: number;
  peakInFlight: number;
  sent: number;
  settled: number;
  timedOut: number;
  cancelled: number;
  cancelSendFailed: number;
  queueRejected: number;
}

export class RpcClient {
  private readonly transport: ChannelTransport;
  private readonly defaultTimeoutMs: number;
  private readonly maxInFlight: number;
  private readonly nextId: () => JsonRpcId;

  private readonly pending = new Map<JsonRpcId, Pending>();
  private readonly pendingByScope = new Map<string, Set<JsonRpcId>>();
  private readonly notificationHandlers = new Map<string, Set<NotificationHandler>>();
  private readonly resyncHooks = new Set<ResyncHook>();
  private seq = 0;
  private prevState: TransportState;
  private ready: boolean;
  private disposers: Unsubscribe[] = [];
  private readonly counters = {
    peakInFlight: 0,
    sent: 0,
    settled: 0,
    timedOut: 0,
    cancelled: 0,
    cancelSendFailed: 0,
    queueRejected: 0,
  };

  // ── D9 handshake state ──
  private negotiated: NegotiatedProtocol | null = null;
  private readonly negotiatedListeners = new Set<(p: NegotiatedProtocol) => void>();
  private helloSent = false;
  private helloRequested = false;

  constructor(transport: ChannelTransport, opts: RpcClientOptions = {}) {
    this.transport = transport;
    this.defaultTimeoutMs = opts.defaultTimeoutMs ?? DEFAULT_TIMEOUT_MS;
    this.maxInFlight = Math.max(1, Math.floor(opts.maxInFlight ?? DEFAULT_MAX_IN_FLIGHT));
    this.nextId = opts.nextId ?? (() => ++this.seq);
    this.prevState = transport.state();
    this.ready = this.prevState === 'connected' && transport.authState() === 'authorized';

    this.disposers.push(
      transport.onControl((f) => this.handleControl(f)),
      transport.onStateChange((s) => this.handleStateChange(s)),
      transport.onAuthChange((auth) => this.handleAuthChange(auth)),
    );
    // D9 handshake is initiated explicitly by the boot code via `hello()` (so
    // ordering vs. the initial control frames is well-defined), then re-run
    // automatically after each reconnect in `handleStateChange`.
  }

  /** Issue a JSON-RPC request. Rejects on timeout, cancel, reconnect, or a
   *  JSON-RPC `error` from the host. */
  request<T = unknown>(
    method: string,
    params?: unknown,
    options: RpcRequestOptions = {},
  ): Promise<T> {
    if (options.signal?.aborted) return Promise.reject(new RpcCancelledError(method));
    if (this.pending.size >= this.maxInFlight) {
      this.counters.queueRejected += 1;
      return Promise.reject(new RpcQueueFullError(method, this.maxInFlight));
    }

    const id = this.nextId();
    const timeoutMs = options.timeoutMs ?? this.defaultTimeoutMs;

    return new Promise<T>((resolve, reject) => {
      const timer =
        timeoutMs > 0
          ? setTimeout(() => {
              if (this.settle(id, () => reject(new RpcTimeoutError(method, timeoutMs)))) {
                this.counters.timedOut += 1;
                this.sendCancel(id);
              }
            }, timeoutMs)
          : null;

      const onAbort = () => {
        if (this.settle(id, () => reject(new RpcCancelledError(method)))) {
          this.counters.cancelled += 1;
          this.sendCancel(id);
        }
      };
      if (options.signal) options.signal.addEventListener('abort', onAbort, { once: true });

      this.pending.set(id, {
        method,
        scope: options.scope,
        resolve: (v) => resolve(v as T),
        reject,
        timer,
        signal: options.signal,
        onAbort,
      });
      if (options.scope) {
        let ids = this.pendingByScope.get(options.scope);
        if (!ids) {
          ids = new Set();
          this.pendingByScope.set(options.scope, ids);
        }
        ids.add(id);
      }
      this.counters.peakInFlight = Math.max(this.counters.peakInFlight, this.pending.size);

      try {
        this.transport.sendControl(buildRequest(id, method, params));
        this.counters.sent += 1;
      } catch (error) {
        this.settle(id, (pending) => {
          pending.reject(error instanceof Error ? error : new Error(String(error)));
        });
      }
    });
  }

  /** Explicitly cancel an in-flight request by id (sends `$/cancel`). */
  cancel(id: JsonRpcId): void {
    if (this.settle(id, (p) => p.reject(new RpcCancelledError(p.method)))) {
      this.counters.cancelled += 1;
      this.sendCancel(id);
    }
  }

  /** Cancel every pending request owned by one lifecycle scope. */
  cancelScope(scope: string): number {
    const ids = [...(this.pendingByScope.get(scope) ?? [])];
    let cancelled = 0;
    for (const id of ids) {
      if (this.settle(id, (p) => p.reject(new RpcCancelledError(p.method)))) {
        cancelled += 1;
        this.counters.cancelled += 1;
        this.sendCancel(id);
      }
    }
    return cancelled;
  }

  /** Fire-and-forget JSON-RPC notification (no id, no response expected). */
  notify(method: string, params?: unknown): void {
    this.transport.sendControl(buildNotification(method, params));
  }

  /** Subscribe to host-pushed notifications for a given method. */
  onNotification(method: string, handler: NotificationHandler): Unsubscribe {
    let set = this.notificationHandlers.get(method);
    if (!set) {
      set = new Set();
      this.notificationHandlers.set(method, set);
    }
    set.add(handler);
    return () => this.notificationHandlers.get(method)?.delete(handler);
  }

  /** Register a hook run after the transport reconnects (re-subscribe panes,
   *  re-pull D10 snapshots). Returns an unsubscribe. */
  onReconnected(hook: ResyncHook): Unsubscribe {
    this.resyncHooks.add(hook);
    return () => this.resyncHooks.delete(hook);
  }

  // ── D9 version / capability handshake ──────────────────────────────────────
  /** Initiate the D9 handshake: send this client's `$/hello`. Idempotent per
   *  connection (a second call before a reconnect is a no-op). Called once by
   *  the boot code after the transport is attached; reconnects re-handshake
   *  automatically. */
  hello(): void {
    this.helloRequested = true;
    if (this.ready) this.sendHello();
  }

  /** The negotiated protocol (capabilities + version), or `null` until the host
   *  has replied to `$/hello`. The bridge reads this to grey out unsupported
   *  IDE panels. */
  get protocol(): NegotiatedProtocol | null {
    return this.negotiated;
  }

  /** True if the host advertised `capability` in the `$/hello` intersection.
   *  Returns `true` while the handshake is still pending (optimistic — panels
   *  appear until the host says otherwise), and `false` if the host rejected us. */
  hasCapability(capability: string): boolean {
    if (this.negotiated === null) return true;
    if (this.negotiated.rejected) return false;
    return this.negotiated.capabilities.has(capability);
  }

  /** Subscribe to the D9 negotiation result. Fires once the host replies to
   *  `$/hello` (or `$/bye`), and again after a reconnect re-handshake. If a
   *  result is already known, the listener is called immediately. */
  onNegotiated(cb: (p: NegotiatedProtocol) => void): Unsubscribe {
    this.negotiatedListeners.add(cb);
    if (this.negotiated) cb(this.negotiated);
    return () => this.negotiatedListeners.delete(cb);
  }

  /** Number of in-flight requests (for tests / diagnostics). */
  get inFlight(): number {
    return this.pending.size;
  }

  /** Snapshot for queue/timeout monitoring; counters are monotonic per client. */
  get diagnostics(): RpcDiagnostics {
    return { inFlight: this.pending.size, ...this.counters };
  }

  /** Detach from the transport and reject any in-flight requests. */
  dispose(): void {
    for (const d of this.disposers) d();
    this.disposers = [];
    this.rejectAllInFlight(() => new RpcReconnectError('dispose'));
  }

  // ── internal ───────────────────────────────────────────────────────────────
  private sendCancel(id: JsonRpcId): void {
    try {
      this.transport.sendControl(buildNotification(CANCEL_METHOD, { id }));
    } catch {
      // The local request is already settled. A broken transport cannot accept
      // cancellation, but must never resurrect the pending entry or break teardown.
      this.counters.cancelSendFailed += 1;
    }
  }

  /** Resolve/reject + clean up one pending entry by id. No-op if unknown. */
  private settle(id: JsonRpcId, run: (p: Pending) => void): boolean {
    const p = this.pending.get(id);
    if (!p) return false;
    this.pending.delete(id);
    if (p.scope) {
      const ids = this.pendingByScope.get(p.scope);
      ids?.delete(id);
      if (ids?.size === 0) this.pendingByScope.delete(p.scope);
    }
    if (p.timer) clearTimeout(p.timer);
    if (p.signal && p.onAbort) p.signal.removeEventListener('abort', p.onAbort);
    run(p);
    return true;
  }

  private handleControl(frame: ControlFrame): void {
    if (isJsonRpcResponse(frame)) {
      if (this.settle(frame.id, (p) => {
        if (isErrorResponse(frame)) {
          p.reject(new RpcRemoteError(p.method, frame.error));
        } else {
          p.resolve(frame.result);
        }
      })) {
        this.counters.settled += 1;
      }
      return;
    }
    if (isJsonRpcNotification(frame)) {
      // D9 handshake replies are notifications too; intercept before the
      // generic notification dispatch so consumers don't see them as data.
      if (frame.method === HELLO_METHOD) {
        this.handleHello(frame.params, false);
        return;
      }
      if (frame.method === BYE_METHOD) {
        this.handleHello(frame.params, true);
        return;
      }
      this.dispatchNotification(frame.method, frame.params);
    }
  }

  /** Send this client's `$/hello` (D9). Idempotent per connection. */
  private sendHello(): void {
    if (this.helloSent) return;
    this.helloSent = true;
    this.transport.sendControl(
      buildNotification(HELLO_METHOD, {
        protocolVersion: CLIENT_PROTOCOL_VERSION,
        terminalProtocolVersion: TERMINAL_PROTOCOL_VERSION,
        capabilities: [...CLIENT_CAPABILITIES],
      }),
    );
  }

  /** Process the host's `$/hello` (or `$/bye`) reply and store the negotiated
   *  capability intersection. */
  private handleHello(params: unknown, rejected: boolean): void {
    const p = (params ?? {}) as {
      protocolVersion?: number;
      terminalProtocolVersion?: number;
      capabilities?: unknown;
      reason?: string;
    };
    const terminalProtocolVersion = typeof p.terminalProtocolVersion === 'number'
      ? p.terminalProtocolVersion
      : 0;
    const terminalRejected = !rejected && terminalProtocolVersion !== TERMINAL_PROTOCOL_VERSION;
    const caps = Array.isArray(p.capabilities)
      ? new Set(p.capabilities.filter((c): c is string => typeof c === 'string'))
      : new Set<string>();
    this.negotiated = {
      protocolVersion: typeof p.protocolVersion === 'number' ? p.protocolVersion : 0,
      terminalProtocolVersion,
      capabilities: caps,
      rejected: rejected || terminalRejected,
      reason: typeof p.reason === 'string'
        ? p.reason
        : terminalRejected
          ? 'terminal-protocol-upgrade-required'
          : undefined,
    };
    for (const cb of this.negotiatedListeners) {
      try {
        cb(this.negotiated);
      } catch (e) {
        console.error('[rpcClient] negotiated listener threw', e);
      }
    }
  }

  private dispatchNotification(method: string, params: unknown): void {
    const set = this.notificationHandlers.get(method);
    if (!set || set.size === 0) return;
    for (const h of set) {
      try {
        h(params);
      } catch (e) {
        console.error(`[rpcClient] notification handler for "${method}" threw`, e);
      }
    }
  }

  private handleStateChange(state: TransportState): void {
    const prev = this.prevState;
    this.prevState = state;

    // Leaving a live connection (reconnecting / dropped) → reject in-flight.
    // Requests are never silently replayed; upper layers retry idempotently.
    if (
      (state === 'reconnecting' || state === 'disconnected' || state === 'error') &&
      prev === 'connected'
    ) {
      this.ready = false;
      this.rejectAllInFlight((m) => new RpcReconnectError(m));
    }

    // Cloud WebRTC reaches transport connected before its in-band TOTP gate is
    // authorized. Do not send business frames on that intermediate edge: the
    // host correctly drops them and there would otherwise be no post-auth retry.
    if (state === 'connected' && this.transport.authState() === 'authorized') this.becomeReady();
  }

  private handleAuthChange(auth: AuthState): void {
    if (auth !== 'authorized') {
      this.ready = false;
      return;
    }
    if (this.transport.state() === 'connected') this.becomeReady();
  }

  /** Enter business-ready exactly once per connection/auth cycle. */
  private becomeReady(): void {
    if (this.ready) return;
    this.ready = true;
    this.helloSent = false;
    if (this.helloRequested) this.sendHello();
    for (const hook of this.resyncHooks) {
      try {
        hook();
      } catch (e) {
        console.error('[rpcClient] resync hook threw', e);
      }
    }
  }

  private rejectAllInFlight(makeError: (method: string) => Error): void {
    const entries = [...this.pending.values()];
    this.pending.clear();
    this.pendingByScope.clear();
    for (const p of entries) {
      if (p.timer) clearTimeout(p.timer);
      if (p.signal && p.onAbort) p.signal.removeEventListener('abort', p.onAbort);
      p.reject(makeError(p.method));
    }
  }
}
