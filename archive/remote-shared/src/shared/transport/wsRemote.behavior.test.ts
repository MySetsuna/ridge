import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { RemoteConnection, type PaneRef } from './wsRemote';

class FakeWebSocket {
	static readonly OPEN = 1;
	static readonly CONNECTING = 0;
	static readonly CLOSED = 3;
	static latest: FakeWebSocket | null = null;

	readonly sent: Record<string, unknown>[] = [];
	readonly url: string;
	readyState = FakeWebSocket.OPEN;
	binaryType = '';
	onopen: (() => void) | null = null;
	onclose: ((event: { code: number }) => void) | null = null;
	onerror: (() => void) | null = null;
	onmessage: ((event: MessageEvent) => void) | null = null;

	constructor(url: string) {
		this.url = url;
		FakeWebSocket.latest = this;
	}

	send(raw: string): void {
		this.sent.push(JSON.parse(raw) as Record<string, unknown>);
	}

	open(): void { this.onopen?.(); }

	receive(message: Record<string, unknown>): void {
		this.onmessage?.({ data: JSON.stringify(message) } as MessageEvent);
	}

	receiveBinary(bytes: Uint8Array): void {
		this.onmessage?.({ data: bytes.buffer } as MessageEvent);
	}

	close(): void {
		this.readyState = FakeWebSocket.CLOSED;
		this.onclose?.({ code: 1000 });
	}
}

const pane: PaneRef = { workspaceId: 'workspace-a', paneId: 'pane-a' };

function connect(): { conn: RemoteConnection; ws: FakeWebSocket } {
	const conn = new RemoteConnection();
	conn.connect('127.0.0.1', 9527, 'token', 'token', false);
	const ws = FakeWebSocket.latest;
	if (!ws) throw new Error('fake socket was not created');
	ws.open();
	return { conn, ws };
}

function invoke(ws: FakeWebSocket, method: string, result: unknown = null, error?: unknown): void {
	const frame = [...ws.sent].reverse().find((item) => item.cmd === method);
	if (!frame) throw new Error(`missing invoke frame: ${method}`);
	ws.receive({ type: 'invoke-result', _reqId: frame._reqId, _result: result, _error: error });
}

async function settle(): Promise<void> {
	await Promise.resolve();
	await Promise.resolve();
}

describe('RemoteConnection public communication contract', () => {
  it('binds create requests to a workspace and rejects a cross-workspace receipt', async () => {
    const { conn, ws } = connect();
    const request = conn.createPane('pwsh', 'workspace-a');
    const receipt = expect(request).rejects.toThrow(/workspace/i);
    expect(ws.sent.find(frame => frame.type === 'create-pane')).toMatchObject({ workspaceId: 'workspace-a', shell: 'pwsh' });
    ws.receive({ type: 'create-pane-result', success: true, workspaceId: 'workspace-b', paneId: 'pane-b' });
    await receipt;
    conn.disconnect();
  });

  it('uses distinct input sources for fresh controllers of the same pane', async () => {
    const first = connect();
    first.conn.sendStdin(pane, 'a', [{ ...pane }, 'epoch', 1] as const);
    await vi.advanceTimersByTimeAsync(0);
    const firstFrame = first.ws.sent.find(frame => frame.cmd === 'write_terminal_input');
    const second = connect();
    second.conn.sendStdin(pane, 'b', [{ ...pane }, 'epoch', 1] as const);
    await vi.advanceTimersByTimeAsync(0);
    const secondFrame = second.ws.sent.find(frame => frame.cmd === 'write_terminal_input');
    expect(firstFrame).toBeDefined();
    expect(secondFrame).toBeDefined();
    const firstParams = (firstFrame!.args as { input: Record<string, unknown> }).input;
    const secondParams = (secondFrame!.args as { input: Record<string, unknown> }).input;
    expect(firstParams.sequence).toBe(1);
    expect(secondParams.sequence).toBe(1);
    expect(secondParams.sourceId).not.toBe(firstParams.sourceId);
    first.conn.disconnect();
    second.conn.disconnect();
  });
	beforeEach(() => {
		vi.useFakeTimers();
		vi.stubGlobal('WebSocket', FakeWebSocket);
		vi.stubGlobal('location', { protocol: 'http:' });
		vi.stubGlobal('document', {
			hidden: false,
			addEventListener: vi.fn(),
			removeEventListener: vi.fn(),
		});
		vi.stubGlobal('window', {
			addEventListener: vi.fn(),
			removeEventListener: vi.fn(),
			reload: vi.fn(),
		});
		vi.spyOn(console, 'log').mockImplementation(() => {});
	});

	afterEach(() => {
		vi.restoreAllMocks();
		vi.unstubAllGlobals();
		FakeWebSocket.latest = null;
		vi.useRealTimers();
	});

	it('routes protocol events, binary PTY bytes, theme, capabilities, and output snapshots', () => {
		const { conn, ws } = connect();
		const messages: Record<string, unknown>[] = [];
		const raw: string[] = [];
		const metadata: unknown[] = [];
		const resized: unknown[] = [];
		const themes: unknown[] = [];
		conn.onMessage((message) => messages.push(message));
		conn.onRawBytes((ref, bytes) => raw.push(`${ref.workspaceId}:${ref.paneId}:${bytes[0]}`));
		conn.onMetadata((ref, title, cwd) => metadata.push([ref, title, cwd]));
    conn.onPtyResize((ref, rows, cols, owner) => resized.push([ref, rows, cols, owner]));
		conn.onTheme((colors, type) => themes.push([colors, type]));
		const capabilityChanges = vi.fn();
		conn.onCapabilitiesChanged(capabilityChanges);

		ws.receive({ type: 'hello', capabilities: ['pane', 'fs'] });
		ws.receive({ type: 'pty-meta', workspaceId: 'workspace-a', paneId: 'pane-a', title: 'Shell', cwd: 'C:/repo' });
    ws.receive({ type: 'pty-resized', workspaceId: 'workspace-a', paneId: 'pane-a', rows: 24, cols: 80, owner: 'remote' });
		ws.receive({ type: 'theme', id: 'dark', themeType: 'dark', colors: { background: '#000' } });
		ws.receive({ type: 'output', workspaceId: 'workspace-a', paneId: 'pane-a', data: 'one\ntwo' });
		ws.receive({ type: 'delta', workspaceId: 'workspace-a', paneId: 'pane-a', data: 'delta' });

		const paneId = '01234567-89ab-cdef-0123-456789abcdef';
		const bytes = new Uint8Array(17);
		for (let i = 0; i < 16; i++) bytes[i] = Number.parseInt(paneId.replaceAll('-', '').slice(i * 2, i * 2 + 2), 16);
		bytes[16] = 7;
		conn.subscribePane({ workspaceId: 'workspace-a', paneId });
		ws.receiveBinary(bytes);

		expect(conn.state()).toBe('connected');
		expect(conn.hasCapability('pane')).toBe(true);
		expect(conn.hasCapability('teammate')).toBe(false);
		expect(conn.lastTheme()).toEqual({ id: 'dark', themeType: 'dark', colors: { background: '#000' } });
		expect(conn.getPaneOutput(pane)).toEqual(['one', 'two']);
		expect(messages.map((message) => message.type)).toEqual(['hello', 'output', 'delta']);
		expect(raw).toEqual([`workspace-a:${paneId}:7`]);
		expect(metadata[0]).toEqual([{ workspaceId: 'workspace-a', paneId: 'pane-a' }, 'Shell', 'C:/repo']);
    expect(resized[0]).toEqual([{ workspaceId: 'workspace-a', paneId: 'pane-a' }, 24, 80, 'remote']);
		expect(themes).toEqual([[{ background: '#000' }, 'dark']]);
		expect(capabilityChanges).toHaveBeenCalledTimes(2);
		conn.disconnect();
	});

	it('keeps terminal-v2 envelopes atomic and sends an activation fence with the subscription', () => {
		const { conn, ws } = connect();
		const frames: Uint8Array[] = [];
		conn.onTerminalFrame((frame) => frames.push(frame));
		conn.activatePane?.(pane, { active: true, activationId: 23 });
		const semantic = new Uint8Array([0x13, 4, 5, 6, 7]);
		ws.receiveBinary(semantic);

		expect(ws.sent).toContainEqual({
			type: 'subscribe-pane',
			workspaceId: pane.workspaceId,
			paneId: pane.paneId,
			active: true,
			activationId: 23,
		});
		expect(frames).toEqual([semantic]);
		conn.disconnect();
	});

	it('fails with an explicit upgrade message when a real host advertises an incompatible terminal protocol', () => {
		const { conn, ws } = connect();
		ws.receive({
			type: 'hello',
			protocol: 'ridge-remote-ws',
			terminalProtocolVersion: 2,
		});
		expect(conn.state()).toBe('error');
		expect(conn.lastFailure()?.message).toContain('升级 Ridge/rdg');
		expect(ws.readyState).toBe(FakeWebSocket.CLOSED);
	});

	it('uses the typed Agent, HITL, workspace, shell, and saved-history APIs', async () => {
		const { conn, ws } = connect();
		conn.listPanes();
		conn.listFiles('src');
		conn.listGitStatus();
		conn.subscribePane(pane, { resume: true, sinceSeq: 9, active: false });
		conn.resyncPane(pane);
		conn.resizePane('pane-a', 24, 80, 800, 400);
		conn.cycleTheme('dark');
		conn.setHostClipboard('copied');
		conn.pruneOutputs(new Set([pane.workspaceId + ':' + pane.paneId]));

		const workspaces = conn.listWorkspaces();
		ws.receive({ type: 'workspaces', workspaces: [{ id: 'workspace-a', name: 'Ridge', active: true, capabilities: ['pane'] }] });
		await expect(workspaces).resolves.toEqual({ workspaces: [expect.objectContaining({ id: 'workspace-a' })] });

		const topology = conn.getTeammateTopology('workspace-a');
		invoke(ws, 'get_teammate_topology', { roster: [], leaderId: null, edges: [] });
		await expect(topology).resolves.toEqual({ roster: [], leaderId: null, edges: [] });
		const target = { ...pane, agentId: 'agent-1', generation: 2, lease: 'lease-2' };
		const receipt = conn.sendAgentMessage(target, 'hello', 'stable-intent');
		expect(ws.sent.at(-1)?.args).toEqual({ ...target, message: 'hello', idempotency_key: 'stable-intent' });
		invoke(ws, 'send_agent_message', {
			messageId: 'm1', deliveryId: 'd1', targetKey: 'workspace-a:pane-a', status: 'accepted',
			deliveryAdapter: 'hub', deliveryReliability: 'durable', terminalAccepted: false, agentAcknowledged: true,
		});
		await expect(receipt).resolves.toMatchObject({ messageId: 'm1' });
		const status = conn.getAgentMessageDelivery(target, 'd1');
		expect(ws.sent.at(-1)).toMatchObject({ cmd: 'get_agent_message_delivery_status', args: { ...target, deliveryId: 'd1' } });
		invoke(ws, 'get_agent_message_delivery_status', { deliveryId: 'd1', execution: { state: 'running' } });
		await expect(status).resolves.toMatchObject({ execution: { state: 'running' } });
		const cancellation = conn.cancelAgentMessage(target, 'd1');
		expect(ws.sent.at(-1)).toMatchObject({ cmd: 'cancel_agent_message', args: { ...target, deliveryId: 'd1' } });
		invoke(ws, 'cancel_agent_message', { deliveryId: 'd1', execution: { state: 'cancelled' } });
		await expect(cancellation).resolves.toMatchObject({ execution: { state: 'cancelled' } });
		const history = conn.listAgentHistory('workspace-a', 1000);
		invoke(ws, 'read_agent_recent_replies', []);
		await expect(history).resolves.toEqual([]);
		const groups = conn.setTeammateGroups('workspace-a', [], 3);
		expect(ws.sent.at(-1)).toMatchObject({args:{workspaceId:'workspace-a',expectedRevision:3}});
		invoke(ws, 'set_teammate_groups', {groups:[],groupsRevision:4});
		await expect(groups).resolves.toEqual({groups:[],groupsRevision:4});
		const sentBeforeResume = ws.sent.length;
		await expect(conn.resumeAgentSession('workspace-a', 'codex', 'session-1', 'C:/repo')).rejects.toThrow('Restore the Agent in its terminal');
		expect(ws.sent.length).toBe(sentBeforeResume);

		const hitl = conn.listHitlPending();
		invoke(ws, 'list_hitl_pending', [{ id: 'h1' }]);
		await expect(hitl).resolves.toEqual([{ id: 'h1' }]);
		const verdict = conn.resolveHitlRemote('h1', 'nonce', 'approve');
		invoke(ws, 'resolve_hitl_remote', { outcome: 'approved' });
		await expect(verdict).resolves.toBe('approved');
		const health = conn.getOrchestrationHealth();
		invoke(ws, 'get_orchestration_health', { suspendedAgents: 2, pendingHitl: 3 });
		await expect(health).resolves.toEqual({ suspendedAgents: 2, pendingHitl: 3 });
		const shells = conn.listShells();
		invoke(ws, 'detect_available_shells', [{ id: 'pwsh', label: 'PowerShell', program: 'pwsh', args: [] }]);
		await expect(shells).resolves.toEqual([expect.objectContaining({ id: 'pwsh' })]);
		const changed = conn.changePaneShell('workspace-a', 'pane-a', { id: 'pwsh', label: 'PowerShell', program: 'pwsh', args: ['-NoLogo'] });
		invoke(ws, 'change_pane_shell');
		await settle();
		invoke(ws, 'activate_pane_pty');
		await expect(changed).resolves.toBeUndefined();

		const switched = conn.switchWorkspace('workspace-b');
		ws.receive({ type: 'switch-workspace-result', success: true });
		await expect(switched).resolves.toBe(true);
		const created = conn.createWorkspace('New');
		ws.receive({ type: 'create-workspace-result', success: true, workspaceId: 'workspace-b' });
		await expect(created).resolves.toBe('workspace-b');
		const renamed = conn.renameWorkspace('workspace-b', 'Renamed');
		invoke(ws, 'rename_workspace');
		await expect(renamed).resolves.toBe(true);
		const saved = conn.saveWorkspace('workspace-b', 'Renamed');
		invoke(ws, 'save_workspace_to_file');
		await expect(saved).resolves.toBe(true);
		const savedFiles = conn.listSavedWorkspaceFiles();
		invoke(ws, 'list_saved_workspace_files', [{ name: 'Ridge', path: 'C:/Ridge.json', mtime_secs: 42 }, { path: '' }]);
		await expect(savedFiles).resolves.toEqual([{ name: 'Ridge', path: 'C:/Ridge.json', mtimeSecs: 42 }]);
		const opened = conn.openWorkspaceFromFile('C:/Ridge.json');
		invoke(ws, 'open_workspace_from_file', 'workspace-b');
		await expect(opened).resolves.toBe('workspace-b');
		const createdPane = conn.createPane('pwsh');
		ws.receive({ type: 'create-pane-result', success: true, paneId: 'pane-b' });
		await expect(createdPane).resolves.toBe('pane-b');
		const closedPane = conn.closePane(pane);
		ws.receive({ type: 'close-pane-result', success: true });
		await expect(closedPane).resolves.toBe(true);
		const closedWorkspace = conn.closeWorkspace('workspace-b');
		ws.receive({ type: 'close-workspace-result', success: false });
		await expect(closedWorkspace).resolves.toBe(false);
		const listedPanes = conn.listWorkspacePanes('workspace-b');
		ws.receive({ type: 'workspace-panes', workspaceId: 'workspace-b', panes: [{ id: 'pane-b' }] });
		await expect(listedPanes).resolves.toEqual([{ id: 'pane-b' }]);
		const project = conn.requestCurrentProject();
		ws.receive({ type: 'current-project', path: 'C:/repo' });
		await expect(project).resolves.toBe('C:/repo');
		conn.disconnect();
	});

	it('rejects missing credentials and cancels a pending request on disconnect', async () => {
		const conn = new RemoteConnection();
		const states: string[] = [];
		conn.onStateChange((state) => states.push(state));
		conn.connect('127.0.0.1', 9527);
		expect(conn.state()).toBe('error');
		expect(conn.lastFailure()).toMatchObject({ category: 'channel', message: 'missing credential' });

		const active = connect();
		const pending = active.conn.listWorkspaces();
		active.conn.disconnect();
		await expect(pending).rejects.toThrow('disconnected');
		expect(active.conn.state()).toBe('disconnected');
		expect(states).toContain('error');
	});

	it('probes on foreground events, detaches listeners, and bounds output caches', () => {
		const { conn, ws } = connect();
		const messages: Record<string, unknown>[] = [];
		conn.onMessage((message) => messages.push(message));
		const output = Array.from({ length: 5_001 }, () => 'line').join('\n');
		ws.receive({ type: 'output', workspaceId: pane.workspaceId, paneId: pane.paneId, data: output });
		expect(conn.getPaneOutput(pane)).toHaveLength(5_000);
		ws.onmessage?.({ data: '{not-json' } as MessageEvent);
		ws.receive({ type: 'output', paneId: pane.paneId, data: 'ignored' });
		expect(messages).toHaveLength(1);

		const documentStub = document as unknown as { hidden: boolean; addEventListener: ReturnType<typeof vi.fn> };
		const visibility = documentStub.addEventListener.mock.calls.find(([name]) => name === 'visibilitychange')?.[1] as () => void;
		documentStub.hidden = true;
		visibility();
		const beforeProbe = ws.sent.length;
		documentStub.hidden = false;
		visibility();
		expect(ws.sent.slice(beforeProbe)).toContainEqual({ type: 'ping' });
		conn.disconnect();
		expect((document as unknown as { removeEventListener: ReturnType<typeof vi.fn> }).removeEventListener).toHaveBeenCalled();
		expect((window as unknown as { removeEventListener: ReturnType<typeof vi.fn> }).removeEventListener).toHaveBeenCalled();
	});

	it('rejects malformed Agent Hub receipts and propagates structured errors', async () => {
		const { conn, ws } = connect();
		const invalid = conn.sendAgentMessage(pane, 'hello');
		invoke(ws, 'send_agent_message', null);
		await expect(invalid).rejects.toThrow('invalid receipt');

		const denied = conn.sendAgentMessage(pane, 'hello');
		invoke(ws, 'send_agent_message', null, { code: 'STALE_LEASE', message: 'lease changed' });
		await expect(denied).rejects.toThrow('STALE_LEASE');

		const topology = conn.getTeammateTopology('workspace-a');
		invoke(ws, 'get_teammate_topology', null, 'method not supported');
		await expect(topology).rejects.toThrow('method not supported');
		conn.disconnect();
	});

  it('unwraps legacy Rust Result envelopes on LAN invoke responses', async () => {
    const { conn, ws } = connect();
    const topology = conn.getTeammateTopology('workspace-a');
    invoke(ws, 'get_teammate_topology', {
      Ok: { roster: [], leaderId: null, edges: [] },
    });
    await expect(topology).resolves.toEqual({ roster: [], leaderId: null, edges: [] });

    const unsupported = conn.getTeammateTopology('workspace-a');
    invoke(ws, 'get_teammate_topology', {
      Err: 'method not supported by kernel host: get_teammate_topology',
    });
    await expect(unsupported).rejects.toThrow('method not supported by kernel host');
    conn.disconnect();
  });

	it('handles capability downgrades, invalid inputs, queued messages, and auth close', async () => {
		const { conn, ws } = connect();
		const capabilityChanges = vi.fn();
		conn.onCapabilitiesChanged(capabilityChanges);
		conn.subscribePane({ workspaceId: '', paneId: '' });
		expect(conn.sendStdin({ workspaceId: 'workspace-a', paneId: '' }, 'x', [{ ...{ workspaceId: 'workspace-a', paneId: '' } }, 'epoch', 1] as const)).toBe(false);
		expect(conn.sendStdin(pane, '', [{ ...pane }, 'epoch', 1] as const)).toBe(false);
		expect(conn.enqueueStdinTask({ workspaceId: 'workspace-a', paneId: '' }, 'x', [{ ...{ workspaceId: 'workspace-a', paneId: '' } }, 'epoch', 1] as const)).toBe(false);
		ws.receive({ type: 'hello', capabilities: ['pane', 'pane', 7] });
		expect(conn.hasCapability('pane')).toBe(true);
		expect(conn.hasCapability('teammate')).toBe(false);

		ws.receive({ type: 'pty-meta', paneId: 'pane-a', title: 'missing workspace', cwd: null });
		ws.receive({ type: 'pty-resized', workspaceId: 'workspace-a', rows: 24, cols: 80 });
		ws.receive({ type: 'scrollback-meta', workspaceId: 'workspace-a', paneId: 'pane-a', startSeq: 1 });
		const unsupported = conn.getTeammateTopology('workspace-a');
		invoke(ws, 'get_teammate_topology', undefined, 'method not supported');
		await expect(unsupported).rejects.toThrow('method not supported');
		expect(conn.hasCapability('teammate')).toBe(false);

		conn.disconnect();
		const disconnected = conn.listWorkspaces();
		const disconnectedExpectation = expect(disconnected).rejects.toThrow();
		await vi.advanceTimersByTimeAsync(6_000);
		await disconnectedExpectation;

		const auth = connect();
		auth.ws.receive({ t: 'error', code: 'DEVICE_PARKED', message: 'device parked' });
		auth.ws.onclose?.({ code: 4403 });
		expect(auth.conn.state()).toBe('error');
		expect(auth.conn.lastFailure()).toMatchObject({ category: 'parked', message: 'device parked' });
	});

	// §B: pane switch (A → B → A) must not strand paneRefs/paneOutputs for
	// panes the user has left. MainApp now calls ws.pruneOutputs with the
	// live pane key after every (activate|subscribe)Pane; verify the LAN
	// side does not throw on prune, the active pane stays alive, and a
	// re-subscribed retired pane resumes correctly (proving prune did not
	// corrupt internal indices — the actual cache eviction is private).
	it('pruneOutputs keeps the active pane alive and lets retired panes re-subscribe', () => {
		const { conn, ws } = connect();
		const paneA: PaneRef = { workspaceId: 'workspace-a', paneId: 'pane-a' };
		const paneB: PaneRef = { workspaceId: 'workspace-a', paneId: 'pane-b' };
		conn.subscribePane(paneA, { active: false });
		conn.subscribePane(paneB, { active: false });
		conn.activatePane(paneA, { active: true });
		expect(() =>
			conn.pruneOutputs(new Set([`${paneA.workspaceId}:${paneA.paneId}`])),
		).not.toThrow();
		// Active pane A still has an active subscribe frame on the wire.
		const activeBefore = ws.sent.filter((frame) => frame.type === 'subscribe-pane').length;
		expect(activeBefore).toBeGreaterThan(0);
		// Re-subscribing a retired pane must not be silently dropped and
		// must produce a fresh subscribe-pane frame.
		const sentBefore = ws.sent.length;
		conn.subscribePane(paneB, { active: false });
		expect(ws.sent.length).toBeGreaterThan(sentBefore);
		expect(
			ws.sent.slice(sentBefore).some((frame) => frame.type === 'subscribe-pane'),
		).toBe(true);
		conn.disconnect();
	});

	// §A bounded liveness detection: a single missed pong must NOT force-close
	it('keeps the semantic activation fence on resync and removes it when retired', () => {
		const { conn, ws } = connect();
		conn.activatePane(pane, { activationId: 7 });
		conn.resyncPane(pane);
		expect(ws.sent.at(-1)).toMatchObject({ type: 'subscribe-pane', activationId: 7 });
		conn.unregisterPane(pane);
		conn.subscribePane(pane);
		conn.resyncPane(pane);
		expect(ws.sent.at(-1)).not.toHaveProperty('activationId');
		conn.disconnect();
	});

	it('recovers a silently dead foreground socket without repeated user events', () => {
		const { conn, ws } = connect();
		const onReconnect = vi.fn();
		conn.onReconnect(onReconnect);
		conn.ensureConnected();
		vi.advanceTimersByTime(12_000);
		expect(ws.readyState).toBe(WebSocket.CLOSED);
		vi.advanceTimersByTime(2_000);
		const restored = FakeWebSocket.latest!;
		expect(restored).not.toBe(ws);
		expect(new URL(restored.url).searchParams.get('token')).toBe('token');
		restored.open();
		expect(conn.state()).toBe('connected');
		expect(onReconnect).toHaveBeenCalledOnce();
		conn.disconnect();
	});

	it('bounds a reconnect handshake and fences late callbacks from its old socket', () => {
		const { conn, ws } = connect();
		const lateOpen = ws.onopen!;
		ws.close();
		vi.advanceTimersByTime(2_000);
		const stuck = FakeWebSocket.latest!;
		stuck.readyState = WebSocket.CONNECTING;
		lateOpen();
		expect(conn.state()).toBe('connecting');
		vi.advanceTimersByTime(10_000);
		expect(stuck.readyState).toBe(WebSocket.CLOSED);
		conn.ensureConnected();
		const restored = FakeWebSocket.latest!;
		expect(restored).not.toBe(stuck);
		restored.open();
		expect(conn.state()).toBe('connected');
		conn.disconnect();
		vi.advanceTimersByTime(60_000);
		expect(FakeWebSocket.latest).toBe(restored);
	});

	// the socket. The transport should observe the heartbeat, increment the
	// miss counter, and only escalate to a forced close after the configured
	// consecutive threshold — by which point the dead-socket hypothesis is
	// strong enough to justify a reconnect.
	it('does not force-close after a single missed pong', () => {
		const { conn, ws } = connect();
		const documentStub = document as unknown as { hidden: boolean; addEventListener: ReturnType<typeof vi.fn> };
		const visibility = documentStub.addEventListener.mock.calls.find(([name]) => name === 'visibilitychange')?.[1] as () => void;
		documentStub.hidden = false;
		visibility(); // → _pingNow(LIVENESS_PROBE_TIMEOUT_MS)
		vi.advanceTimersByTime(4_500);
		// After ONE missed deadline the socket must still be OPEN.
		expect(ws.readyState).toBe(WebSocket.OPEN);
		expect((conn as unknown as { consecutivePongMisses: number }).consecutivePongMisses).toBeGreaterThanOrEqual(1);
		conn.disconnect();
	});

	it('only forces close after the consecutive-pong-miss threshold', () => {
		const { conn, ws } = connect();
		const documentStub = document as unknown as { hidden: boolean; addEventListener: ReturnType<typeof vi.fn> };
		const visibility = documentStub.addEventListener.mock.calls.find(([name]) => name === 'visibilitychange')?.[1] as () => void;
		// Three deadline fires in a row (no inbound frames between them) must
		// trip the bounded-detection threshold and force-close the socket.
		for (let i = 0; i < 3; i++) {
			documentStub.hidden = false;
			visibility();
			vi.advanceTimersByTime(4_000);
		}
		expect(ws.readyState).toBe(WebSocket.CLOSED);
		expect((conn as unknown as { consecutivePongMisses: number }).consecutivePongMisses).toBeGreaterThanOrEqual(3);
		conn.disconnect();
	});

	it('resets the bounded-detection counter on ANY inbound frame', () => {
		const { conn, ws } = connect();
		const documentStub = document as unknown as { hidden: boolean; addEventListener: ReturnType<typeof vi.fn> };
		const visibility = documentStub.addEventListener.mock.calls.find(([name]) => name === 'visibilitychange')?.[1] as () => void;
		// One missed pong → counter = 1.
		documentStub.hidden = false;
		visibility();
		vi.advanceTimersByTime(4_500);
		expect((conn as unknown as { consecutivePongMisses: number }).consecutivePongMisses).toBeGreaterThanOrEqual(1);
		// Any inbound frame (a hello echo) resets it without closing.
		ws.receive({ type: 'hello', capabilities: ['pane'] });
		expect((conn as unknown as { consecutivePongMisses: number }).consecutivePongMisses).toBe(0);
		expect(ws.readyState).toBe(WebSocket.OPEN);
		conn.disconnect();
	});

	// v9-16 (CHG-032): unregisterPane is the symmetric counterpart to
	// subscribePane for the desktop LAN adapter path. Driven over the real fake
	// socket with host-format pane_frame bytes (16B UUID prefix + raw payload).
	it('unregisterPane drops later binary for that pane only (no cross-pane effect)', () => {
		const { conn, ws } = connect();
		const workspaceId = 'workspace-a';
		const paneA = 'aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee';
		const paneB = 'ffffffff-1111-4222-8333-444444444444';
		const got: string[] = [];
		conn.onRawBytes((ref, bytes) => got.push(`${ref.paneId}:${new TextDecoder().decode(bytes)}`));
		conn.subscribePane({ workspaceId, paneId: paneA });
		conn.subscribePane({ workspaceId, paneId: paneB });
		ws.receiveBinary(hostPaneFrame(paneA, 'MARK-A-1'));
		expect(got).toEqual([`${paneA}:MARK-A-1`]);
		conn.unregisterPane({ workspaceId, paneId: paneA });
		ws.receiveBinary(hostPaneFrame(paneA, 'MARK-A-2-stale'));
		ws.receiveBinary(hostPaneFrame(paneB, 'MARK-B-1'));
		expect(got).toEqual([`${paneA}:MARK-A-1`, `${paneB}:MARK-B-1`]);
		conn.disconnect();
	});

	it('unregisterPane is a no-op for unknown panes and malformed refs', () => {
		const { conn, ws } = connect();
		const got: string[] = [];
		conn.onRawBytes((ref, bytes) => got.push(`${ref.paneId}:${new TextDecoder().decode(bytes)}`));
		expect(() => conn.unregisterPane({ workspaceId: 'workspace-a', paneId: 'no-such-pane' })).not.toThrow();
		expect(() => conn.unregisterPane({ workspaceId: '', paneId: '' })).not.toThrow();
		expect(() => conn.unregisterPane({ workspaceId: 'workspace-a', paneId: '' })).not.toThrow();
		// A later subscribe still registers normally (no poisoned state).
		const paneId = '01234567-89ab-cdef-0123-456789abcdef';
		conn.subscribePane({ workspaceId: 'workspace-a', paneId });
		ws.receiveBinary(hostPaneFrame(paneId, 'ALIVE'));
		expect(got).toEqual([`${paneId}:ALIVE`]);
		conn.disconnect();
	});
});

function hostPaneFrame(paneId: string, text: string): Uint8Array {
	// Mirrors the host's pane_frame wire format (ridge_remote::pane): 16B UUID
	// prefix + raw PTY bytes — the same shape as the existing binary test above.
	const hex = paneId.replaceAll('-', '');
	const frame = new Uint8Array(16 + text.length);
	for (let i = 0; i < 16; i++) frame[i] = Number.parseInt(hex.slice(i * 2, i * 2 + 2), 16);
	frame.set(new TextEncoder().encode(text), 16);
	return frame;
}
