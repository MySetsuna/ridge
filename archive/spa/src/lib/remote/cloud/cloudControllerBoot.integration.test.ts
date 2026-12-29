import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const harness = vi.hoisted(() => {
  const bridge = {
    attach: vi.fn(),
    detach: vi.fn(),
    invoke: vi.fn(),
  };
  const adapter = {
    connect: vi.fn(async () => {}),
    close: vi.fn(),
    dispose: vi.fn(),
    onSessionControl: vi.fn(() => vi.fn()),
    sendSessionControl: vi.fn(),
  };
  class FakeDataProvider {
    constructor(readonly call: unknown) {}
  }
  class FakeProvider {
    static instances: FakeProvider[] = [];
    readonly config: { onTransport?: (info: unknown) => void };
    readonly callbacks: {
      onState: (state: string) => void;
      onFrame: (bytes: Uint8Array) => void;
      onError: (message: string, code?: string) => void;
    };
    readonly wakeUp = vi.fn();
    readonly sendFrame = vi.fn();
    transportInfo: { transport: string; mode: string; caps: string[] } = {
      transport: 'webrtc', mode: 'mux', caps: [],
    };
    state = 'connecting';

    constructor(config: never, callbacks: never) {
      this.config = config;
      this.callbacks = callbacks;
      FakeProvider.instances.push(this);
    }

    getTransportInfo() { return this.transportInfo; }
    getState() { return this.state; }
  }
  return {
    bridge,
    adapter,
    FakeDataProvider,
    FakeProvider,
    createTransport: vi.fn(),
    adapterCallbacks: { onState: vi.fn(), onFrame: vi.fn() },
    setTransport: vi.fn(),
    authSnapshot: vi.fn(),
    refreshAccess: vi.fn(async () => {}),
  };
});

vi.mock('$lib/transport/tauriShim/bridge', () => ({ bridge: harness.bridge }));
vi.mock('$lib/transport', () => ({ setTransport: harness.setTransport }));
vi.mock('$lib/transport/tauri', () => ({ TauriDataProvider: harness.FakeDataProvider }));
vi.mock('@ridge/remote', () => ({ createCloudWebrtcTransportWith: harness.createTransport }));
vi.mock('@ridge/remote/shared/cloud/controllerCloudProvider', () => ({ ControllerCloudProvider: harness.FakeProvider }));
vi.mock('@ridge/remote/shared/cloud/controllerIdentity', () => ({
  getControllerPub: vi.fn(async () => new Uint8Array(32)),
  signTrust: vi.fn(async () => new Uint8Array(64)),
}));
vi.mock('@ridge/remote/shared/cloud/e2ee', () => ({
  computeBindTag: vi.fn(() => new Uint8Array([1, 2, 3])),
  bytesToBase64: vi.fn(() => 'encoded'),
  base64ToBytes: vi.fn(() => null),
}));
vi.mock('@ridge/remote/shared/cloud/auth', () => ({
  cloudAuth: {},
  snapshot: harness.authSnapshot,
  refreshAccess: harness.refreshAccess,
}));

const boot = await import('./cloudControllerBoot');

type EventTargetStub = {
  hidden?: boolean;
  addEventListener: ReturnType<typeof vi.fn>;
  removeEventListener: ReturnType<typeof vi.fn>;
};

function makeEventTarget(hidden = false): EventTargetStub {
  return {
    hidden,
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
  };
}

describe('cloud controller boot wiring', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    harness.bridge.attach.mockReset();
    harness.bridge.detach.mockReset();
    harness.setTransport.mockReset();
    harness.adapterCallbacks = { onState: vi.fn(), onFrame: vi.fn() };
    harness.adapter.onSessionControl.mockClear();
    harness.adapter.sendSessionControl.mockClear();
    harness.createTransport.mockReset().mockImplementation((_device, factory) => {
      factory(harness.adapterCallbacks);
      return harness.adapter;
    });
    harness.adapter.connect.mockClear();
    harness.adapter.close.mockClear();
    harness.adapter.dispose.mockClear();
    harness.authSnapshot.mockReset().mockReturnValue({
      userToken: 'auth-token',
      user: { username: 'auth-user' },
    });
    harness.refreshAccess.mockClear();
    harness.FakeProvider.instances = [];
  });

  afterEach(() => {
    const active = boot.activeCloudController();
    active?.disconnect();
    vi.unstubAllGlobals();
    vi.useRealTimers();
  });

  it('wires bridge, transport, callbacks, refresh timer, and foreground wake-up', async () => {
    const documentStub = makeEventTarget(false);
    const windowStub = makeEventTarget();
    vi.stubGlobal('document', documentStub);
    vi.stubGlobal('window', windowStub);

    const states: string[] = [];
    const errors: Array<[string, string | undefined]> = [];
    const handle = boot.startCloudControllerBoot({
      hostDevice: 'host-1',
      onState: (state) => states.push(state),
      onError: (message, code) => errors.push([message, code]),
    }, { useGlobalWorkspace: false });

    expect(handle.hostDevice).toBe('host-1');
    expect(harness.bridge.attach).toHaveBeenCalledWith(harness.adapter, { useGlobalWorkspace: false });
    expect(harness.setTransport).toHaveBeenCalledWith(expect.any(harness.FakeDataProvider));
    expect(harness.adapter.connect).toHaveBeenCalledOnce();
    expect(boot.activeCloudController()).toBe(handle);

    const provider = harness.FakeProvider.instances[0]!;
    const callbacks = provider.callbacks as { onState: (state: string) => void; onError: (message: string, code?: string) => void };
    callbacks.onState('connected');
    callbacks.onError('temporary', 'NETWORK');
    expect(states).toEqual(['connected']);
    expect(errors).toEqual([['temporary', 'NETWORK']]);

    await vi.advanceTimersByTimeAsync(10 * 60 * 1000);
    expect(harness.refreshAccess).toHaveBeenCalledOnce();

    const visibilityHandler = documentStub.addEventListener.mock.calls.find(([name]) => name === 'visibilitychange')?.[1] as (() => void);
    visibilityHandler();
    await Promise.resolve();
    expect(provider.wakeUp).toHaveBeenCalledOnce();

    expect(boot.startCloudControllerBoot({ hostDevice: 'other-host' })).toBe(handle);
    handle.disconnect();
    expect(harness.bridge.detach).toHaveBeenCalledOnce();
    expect(harness.adapter.close).toHaveBeenCalledOnce();
    expect(harness.adapter.dispose).toHaveBeenCalledOnce();
    expect(boot.activeCloudController()).toBeNull();
    expect(documentStub.removeEventListener).toHaveBeenCalledOnce();
    expect(windowStub.removeEventListener).toHaveBeenCalledTimes(3);
  });

  it('supports isolated fixed-token boot without global lifecycle hooks', () => {
    const documentStub = makeEventTarget(false);
    const windowStub = makeEventTarget();
    vi.stubGlobal('document', documentStub);
    vi.stubGlobal('window', windowStub);

    const handle = boot.startCloudControllerBoot({
      hostDevice: 'isolated-host',
      userToken: 'fixed-token',
      username: 'fixed-user',
      fixedToken: true,
    }, { isolated: true, installGlobalTransport: false });

    expect(boot.activeCloudController()).toBeNull();
    expect(harness.setTransport).not.toHaveBeenCalled();
    expect(documentStub.addEventListener).not.toHaveBeenCalled();
    expect(harness.FakeProvider.instances[0]?.config).toMatchObject({
      username: 'fixed-user',
      baseDomain: undefined,
    });
    handle.disconnect();
    expect(harness.bridge.detach).toHaveBeenCalledOnce();
  });

  it('terminal-bare：跳 trust/TOTP、摘 bridge、裸字节往返，mux 恢复后重挂 bridge', async () => {
    const transports: unknown[] = [];
    const handle = boot.startCloudControllerBoot({
      hostDevice: 'bare-host',
      onTransport: (info) => transports.push(info),
    }, { useGlobalWorkspace: false });
    const provider = harness.FakeProvider.instances[0]!;
    expect(harness.bridge.attach).toHaveBeenCalledOnce();
    expect(handle.isTerminalBare()).toBe(false);

    // mux 帧照旧进 adapter demux。
    const muxFrame = new Uint8Array([0x11, 0x7b]);
    provider.callbacks.onFrame(muxFrame);
    expect(harness.adapterCallbacks.onFrame).toHaveBeenCalledWith(muxFrame);

    // relay-open-ack caps 含 terminal-bare → onTransport 通知 + 摘 bridge。
    const bareInfo = { transport: 'wss-relay', mode: 'terminal-bare', caps: ['terminal-bare'] };
    provider.transportInfo = bareInfo;
    provider.config.onTransport?.(bareInfo);
    expect(transports).toEqual([bareInfo]);
    expect(handle.isTerminalBare()).toBe(true);
    expect(handle.getTransportInfo()).toEqual(bareInfo);
    expect(harness.bridge.detach).toHaveBeenCalledOnce();

    // 裸字节入：不进 adapter demux；无订阅者时缓冲，drain 回放。
    const rawIn = new TextEncoder().encode('hello\r\n');
    provider.callbacks.onFrame(rawIn);
    expect(harness.adapterCallbacks.onFrame).toHaveBeenCalledOnce(); // 仍只有 mux 那次
    expect(handle.drainBareFrames()).toEqual([rawIn]);
    expect(handle.drainBareFrames()).toEqual([]);
    // 有订阅者时直达。
    const received: Uint8Array[] = [];
    const unsub = handle.onBareFrame((b) => received.push(b));
    provider.callbacks.onFrame(rawIn);
    expect(received).toEqual([rawIn]);
    unsub();

    // connected 后：不重挂 bridge、trust/TOTP 直接跳过（不发 control 帧）。
    provider.state = 'connected';
    provider.callbacks.onState('connected');
    expect(harness.bridge.attach).toHaveBeenCalledOnce();
    await expect(handle.tryTrustGrant()).resolves.toBe(true);
    await expect(handle.verifyTotp('123456')).resolves.toBe(true);
    expect(harness.adapter.sendSessionControl).not.toHaveBeenCalled();

    // 裸字节出：键盘输入原样 sendFrame。
    const rawOut = new Uint8Array([0x1b, 0x5b, 0x41]);
    expect(handle.sendBareInput(rawOut)).toBe(true);
    expect(provider.sendFrame).toHaveBeenCalledWith(rawOut);

    // 断线重连期间 mode 暂重置 mux：闩锁保持，UI 不退回门控。
    provider.transportInfo = { transport: 'webrtc', mode: 'mux', caps: [] };
    provider.state = 'connecting';
    provider.callbacks.onState('connecting');
    expect(handle.isTerminalBare()).toBe(true);
    expect(handle.sendBareInput(rawOut)).toBe(false); // mux 形态拒绝裸发

    // 重连证明对端已是 mux：解除闩锁并恢复 bridge/RPC。
    provider.state = 'connected';
    provider.callbacks.onState('connected');
    expect(handle.isTerminalBare()).toBe(false);
    expect(harness.bridge.attach).toHaveBeenCalledTimes(2);

    handle.reconnect();
    expect(provider.wakeUp).toHaveBeenCalledOnce();
    handle.disconnect();
  });
});
