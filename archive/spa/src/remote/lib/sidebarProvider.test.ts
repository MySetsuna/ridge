import { afterEach, describe, expect, it, vi } from 'vitest';
import type { DataProvider } from '$lib/transport';
import { clearRemoteNonGitRoots, createWsSidebarProvider } from './sidebarProvider';
import {
  fetchRemoteAgentHistory,
  fetchRemoteTeamRoster,
  REMOTE_SIDEBAR_STALE_TIME_MS,
  remoteQueryKeys,
} from './remoteQueries';

function makeProvider(overrides: Partial<DataProvider> = {}): DataProvider {
  return {
    getFileTree: vi.fn(async (path: string) => ({ path, children: [] })),
    getDirectoryChildren: vi.fn(),
    pathExists: vi.fn(),
    readFile: vi.fn(async () => 'content'),
    writeFile: vi.fn(async () => undefined),
    renamePath: vi.fn(),
    deletePath: vi.fn(),
    createFile: vi.fn(),
    createDirectory: vi.fn(),
    copyPath: vi.fn(),
    movePath: vi.fn(),
    revealInFileManager: vi.fn(),
    gitStatus: vi.fn(async () => ({ staged: [], unstaged: [], untracked: [], commits: [] })),
    gitStage: vi.fn(),
    gitUnstage: vi.fn(),
    gitCommit: vi.fn(),
    gitPull: vi.fn(),
    gitPush: vi.fn(),
    gitSync: vi.fn(),
    gitCheckout: vi.fn(),
    gitRevert: vi.fn(),
    gitCherryPick: vi.fn(),
    gitReset: vi.fn(),
    gitCreateTag: vi.fn(),
    gitDiscard: vi.fn(),
    gitCleanUntracked: vi.fn(),
    gitDiffFile: vi.fn(async () => ''),
    searchFiles: vi.fn(async () => []),
    ...overrides,
  } as unknown as DataProvider;
}

/** Small QueryClient-shaped test double; production uses TanStack Query. */
class TestQueryClient {
  private readonly cache = new Map<string, { promise: Promise<unknown>; updatedAt: number }>();
  readonly invalidations: unknown[][] = [];

  fetchQuery<T>({
    queryKey,
    queryFn,
    staleTime = 0,
  }: {
    queryKey: readonly unknown[];
    queryFn: () => Promise<T>;
    staleTime?: number;
  }): Promise<T> {
    const key = JSON.stringify(queryKey);
    const hit = this.cache.get(key);
    // TanStack Query evaluates the current fetch's staleTime, not only the
    // value used by the request that populated the cache. An explicit refresh
    // passes staleTime=0 and must therefore bypass a previously fresh entry.
    if (hit && staleTime > 0 && hit.updatedAt + staleTime > Date.now()) return hit.promise as Promise<T>;
    const promise = Promise.resolve().then(queryFn);
    this.cache.set(key, { promise, updatedAt: Date.now() });
    void promise.catch(() => {
      if (this.cache.get(key)?.promise === promise) this.cache.delete(key);
    });
    return promise;
  }

  invalidateQueries({ queryKey }: { queryKey: readonly unknown[] }): void {
    this.invalidations.push([...queryKey]);
    for (const key of this.cache.keys()) if (queryKey.every((part,index)=>JSON.parse(key)[index]===part)) this.cache.delete(key);
  }
}

afterEach(() => {
  clearRemoteNonGitRoots();
  vi.restoreAllMocks();
});

describe('remote sidebar query contract', () => {
  it('forwards the confirmed baseline and keeps cached snapshots on a rejected save', async () => {
    const writeFileIfUnchanged=vi.fn<NonNullable<DataProvider['writeFileIfUnchanged']>>(async()=>{ throw new Error('FILE_CONFLICT'); });
    const dp=makeProvider({writeFileIfUnchanged});
    const client=new TestQueryClient();
    const sidebar=createWsSidebarProvider('/repo',dp,{queryClient:client,sessionId:96});
    await expect(sidebar.readFile('/repo/a')).resolves.toBe('content');
    await expect(sidebar.writeFileIfUnchanged!('/repo/a','new draft','old confirmed')).rejects.toThrow('FILE_CONFLICT');
    expect(writeFileIfUnchanged).toHaveBeenCalledExactlyOnceWith('/repo/a','new draft','old confirmed');
    expect(client.invalidations).toEqual([]);
    await expect(sidebar.readFile('/repo/a')).resolves.toBe('content');
    expect(dp.readFile).toHaveBeenCalledTimes(1);
  });
  it('refuses a legacy adapter instead of silently using its unconditional write', async () => {
    const dp=makeProvider();
    const sidebar=createWsSidebarProvider('/repo',dp);
    await expect(sidebar.writeFileIfUnchanged!('/repo/a','draft','confirmed')).rejects.toThrow('CONDITIONAL_SAVE_UNAVAILABLE');
    expect(dp.writeFile).not.toHaveBeenCalled();
  });
  it('uses stable, session- and cwd-scoped keys', () => {
    expect(remoteQueryKeys.sidebarFiles(4, 'C:\\Repo\\', 'C:\\Repo\\', 1))
      .toEqual(['remote', 4, 'sidebar', '', '', '', 'files', 'c:/repo', 'c:/repo', 1]);
    expect(remoteQueryKeys.sidebarFiles(4, 'C:\\Repo', 'C:\\Repo', 1))
      .toEqual(remoteQueryKeys.sidebarFiles(4, 'C:\\Repo\\', 'C:\\Repo\\', 1));
    expect(remoteQueryKeys.sidebarGit(4, '/repo'))
      .not.toEqual(remoteQueryKeys.sidebarGit(5, '/repo'));
  });

  it('separates identical paths across workspace, pane, and branch scope', () => {
    const a = remoteQueryKeys.sidebarGit(4, '/repo', {
      workspaceId: 'ws-a', paneId: 'pane-a', branch: 'main',
    });
    const b = remoteQueryKeys.sidebarGit(4, '/repo', {
      workspaceId: 'ws-b', paneId: 'pane-a', branch: 'main',
    });
    const c = remoteQueryKeys.sidebarGit(4, '/repo', {
      workspaceId: 'ws-a', paneId: 'pane-a', branch: 'feature',
    });
    expect(a).not.toEqual(b);
    expect(a).not.toEqual(c);
  });

  it('single-flights and caches identical file requests across sidebar remounts', async () => {
    const client = new TestQueryClient();
    const gate: { resolve?: (value: { name: string; path: string; is_dir: boolean; children: [] }) => void } = {};
    const getFileTree = vi.fn((_path: string) => new Promise<{ name: string; path: string; is_dir: boolean; children: [] }>((resolve) => {
      gate.resolve = resolve;
    }));
    const dp = makeProvider({ getFileTree });
    const options = { queryClient: client, sessionId: 4, staleTime: REMOTE_SIDEBAR_STALE_TIME_MS };
    const firstProvider = createWsSidebarProvider('C:\\Repo', dp, options);
    const secondProvider = createWsSidebarProvider('C:\\Repo', dp, options);

    const first = firstProvider.listDir('');
    const second = secondProvider.listDir('');
    await Promise.resolve();
    expect(getFileTree).toHaveBeenCalledOnce();
    gate.resolve?.({ name: 'Repo', path: 'C:\\Repo', is_dir: true, children: [] });
    await expect(Promise.all([first, second])).resolves.toHaveLength(2);

    await firstProvider.listDir('');
    expect(getFileTree).toHaveBeenCalledOnce();
  });

  it('single-flights Git status but keeps cwd identities separate', async () => {
    const client = new TestQueryClient();
    const gitStatus = vi.fn(async () => ({
      current_branch: 'main',
      branches: ['main', 'feature/topic'],
      staged: [],
      unstaged: [],
      untracked: [],
      commits: [{ hash: 'head', msg: 'head commit', time: 'now', refs: ['head:', 'branch:main'] }],
    }));
    const dp = makeProvider({ gitStatus });
    const a = createWsSidebarProvider('/repo-a', dp, { queryClient: client, sessionId: 7 });
    const b = createWsSidebarProvider('/repo-b', dp, { queryClient: client, sessionId: 7 });

    const [first] = await Promise.all([a.gitStatus(), a.gitStatus(), b.gitStatus()]);
    expect(first.branches).toEqual(['main', 'feature/topic']);
    expect(first.commits[0]?.refs).toEqual(['head:', 'branch:main']);
    expect(gitStatus).toHaveBeenCalledTimes(2);
    expect(gitStatus).toHaveBeenNthCalledWith(1, '/repo-a', undefined);
    expect(gitStatus).toHaveBeenNthCalledWith(2, '/repo-b', undefined);
  });

  it('explicitly refreshes a cached directory without changing its Query key', async () => {
    const client = new TestQueryClient();
    const getFileTree = vi.fn(async (path: string) => ({
      name: 'repo',
      path,
      is_dir: true,
      children: [],
    }));
    const sidebar = createWsSidebarProvider('/repo', makeProvider({ getFileTree }), {
      queryClient: client,
      sessionId: 8,
      staleTime: 60_000,
    });

    await sidebar.listDir('');
    expect(getFileTree).toHaveBeenCalledOnce();
    await sidebar.listDir('');
    expect(getFileTree).toHaveBeenCalledOnce();
    await new Promise((resolve) => setTimeout(resolve, 2));
    await sidebar.refreshDir?.('');
    expect(getFileTree).toHaveBeenCalledTimes(2);
  });

  it('explicitly refreshes cached Git status while retaining non-Git fencing', async () => {
    const client = new TestQueryClient();
    const gitStatus = vi.fn(async () => ({
      is_git_repo: true,
      current_branch: 'main',
      staged: [],
      unstaged: [],
      untracked: [],
      commits: [],
    }));
    const sidebar = createWsSidebarProvider('/repo', makeProvider({ gitStatus }), {
      queryClient: client,
      sessionId: 8,
      staleTime: 60_000,
    });

    await sidebar.gitStatus();
    await sidebar.gitStatus();
    expect(gitStatus).toHaveBeenCalledOnce();
    await new Promise((resolve) => setTimeout(resolve, 2));
    await sidebar.refreshGit?.();
    expect(gitStatus).toHaveBeenCalledTimes(2);
  });

  it('caches lazy Graph history separately from the initial Git status', async () => {
    const client = new TestQueryClient();
    const gitGraph = vi.fn(async () => ({
      branches: ['main'],
      commits: [{ hash: 'head', msg: 'head', time: 'now', author: 'a', refs: ['head:'] }],
    }));
    const sidebar = createWsSidebarProvider('/repo', makeProvider({ gitGraph }), {
      queryClient: client,
      sessionId: 9,
    });

    const [first, second] = await Promise.all([sidebar.gitGraph?.(), sidebar.gitGraph?.()]);
    expect(first?.branches).toEqual(['main']);
    expect(second?.commits[0]?.hash).toBe('head');
    expect(gitGraph).toHaveBeenCalledOnce();
    await sidebar.gitGraph?.();
    expect(gitGraph).toHaveBeenCalledOnce();
  });

  it('keeps a clean Git repository visible when status has no files or commits', async () => {
    const dp = makeProvider({
      gitStatus: vi.fn(async () => ({
        is_git_repo: true,
        current_branch: 'main',
        staged: [],
        unstaged: [],
        untracked: [],
        commits: [],
      })),
    });
    const info = await createWsSidebarProvider('/clean-repo', dp).gitStatus();
    expect(info.isGitRepo).toBe(true);
    expect(info.files).toEqual([]);
    expect(info.currentBranch).toBe('main');
  });

  it('defaults successful legacy Git responses to repository=true', async () => {
    const dp = makeProvider({
      gitStatus: vi.fn(async () => ({ staged: [], unstaged: [], untracked: [], commits: [] })),
    });
    await expect(createWsSidebarProvider('/legacy-clean-repo', dp).gitStatus())
      .resolves.toMatchObject({ isGitRepo: true });
  });

  it('caches an explicit non-Git result for the provider root', async () => {
    const gitStatus = vi.fn(async () => { throw new Error('Not a git repo: /tmp/no-repo'); });
    const sidebar = createWsSidebarProvider('/tmp/no-repo', makeProvider({ gitStatus }));

    await expect(sidebar.gitStatus()).resolves.toMatchObject({ isGitRepo: false });
    await expect(sidebar.gitStatus()).resolves.toMatchObject({ isGitRepo: false });
    expect(gitStatus).toHaveBeenCalledOnce();
  });

  it('keeps a non-Git result across sidebar provider remounts in one session', async () => {
    const gitStatus = vi.fn(async () => { throw new Error('fatal: not a git repository'); });
    const dp = makeProvider({ gitStatus });
    const first = createWsSidebarProvider('/tmp/no-repo', dp, {
      queryClient: new TestQueryClient(),
      sessionId: 41,
      staleTime: 0,
    });
    await expect(first.gitStatus()).resolves.toMatchObject({ isGitRepo: false });

    // Drawer tab changes create a new provider and may use a fresh QueryClient
    // in a test/host boundary; the session-level negative result still fences
    // the second call until the root changes.
    const remounted = createWsSidebarProvider('/tmp/no-repo', dp, {
      queryClient: new TestQueryClient(),
      sessionId: 41,
      staleTime: 0,
    });
    await expect(remounted.gitStatus()).resolves.toMatchObject({ isGitRepo: false });
    expect(gitStatus).toHaveBeenCalledOnce();

    const otherRoot = createWsSidebarProvider('/tmp/other-dir', dp, {
      queryClient: new TestQueryClient(),
      sessionId: 41,
      staleTime: 0,
    });
    await expect(otherRoot.gitStatus()).resolves.toMatchObject({ isGitRepo: false });
    expect(gitStatus).toHaveBeenCalledTimes(2);
  });

  it('does not turn transport failures into a cached non-Git result', async () => {
    const gitStatus = vi.fn(async () => { throw new Error('socket timed out'); });
    const sidebar = createWsSidebarProvider('/tmp/repo', makeProvider({ gitStatus }));

    await expect(sidebar.gitStatus()).rejects.toThrow('socket timed out');
    await expect(sidebar.gitStatus()).rejects.toThrow('socket timed out');
    expect(gitStatus).toHaveBeenCalledTimes(2);
  });

  it('caches Agent roster and history across sidebar remounts', async () => {
    const client = new TestQueryClient();
    const topology = { roster: [], leaderId: null, edges: [] };
    const link = {
      getTeammateTopology: vi.fn(async () => topology),
      listHitlPending: vi.fn(async () => []),
      getOrchestrationHealth: vi.fn(async () => ({ suspendedAgents: 0, pendingHitl: 0 })),
      listAgentHistory: vi.fn(async () => []),
    } as unknown as import('@ridge/remote').RemoteLink;

    await Promise.all([
      fetchRemoteTeamRoster(link, client, 12, 'workspace-a'),
      fetchRemoteTeamRoster(link, client, 12, 'workspace-a'),
      fetchRemoteAgentHistory(link, client, 12, 'workspace-a'),
      fetchRemoteAgentHistory(link, client, 12, 'workspace-a'),
    ]);
    expect(link.getTeammateTopology).toHaveBeenCalledOnce();
    expect(link.listHitlPending).toHaveBeenCalledOnce();
    expect(link.getOrchestrationHealth).toHaveBeenCalledOnce();
    expect(link.listAgentHistory).toHaveBeenCalledOnce();

    await fetchRemoteTeamRoster(link, client, 12, 'workspace-a');
    await fetchRemoteAgentHistory(link, client, 12, 'workspace-a');
    expect(link.getTeammateTopology).toHaveBeenCalledOnce();
    expect(link.listAgentHistory).toHaveBeenCalledOnce();

    await fetchRemoteTeamRoster(link, client, 12, 'workspace-b');
    expect(link.getTeammateTopology).toHaveBeenCalledTimes(2);
  });

  it('delegates Git mutations and invalidates only affected Query keys', async () => {
    const client = new TestQueryClient();
    const gitCommit = vi.fn(async () => undefined);
    const gitPush = vi.fn(async () => undefined);
    const dp = makeProvider({ gitCommit, gitPush });
    const sidebar = createWsSidebarProvider('/repo', dp, {
      queryClient: client,
      sessionId: 9,
      workspaceId: 'ws-1',
      paneId: 'pane-1',
      branch: 'main',
    });

    await sidebar.gitCommit?.('message');
    await sidebar.gitPush?.(true);
    expect(gitCommit).toHaveBeenCalledWith('/repo', 'message', false);
    expect(gitPush).toHaveBeenCalledWith('/repo', true);
    expect(client.invalidations).toEqual([
      ['remote', 9, 'sidebar', 'ws-1', 'pane-1', 'main', 'git', '/repo'],
      ['remote', 9, 'sidebar', 'ws-1', 'pane-1', 'main', 'git-graph', '/repo'],
      ['remote', 9, 'sidebar', 'ws-1', 'pane-1', 'main', 'diff', '/repo'],
      ['remote', 9, 'sidebar', 'ws-1', 'pane-1', 'main', 'git', '/repo'],
      ['remote', 9, 'sidebar', 'ws-1', 'pane-1', 'main', 'git-graph', '/repo'],
    ]);
  });

  it('file writes invalidate file/diff/git/search snapshots without evicting unrelated keys', async () => {
    const client = new TestQueryClient();
    const dp = makeProvider({ writeFile: vi.fn(async () => undefined) });
    const sidebar = createWsSidebarProvider('/repo', dp, {
      queryClient: client,
      sessionId: 10,
      workspaceId: 'ws-1',
      paneId: 'pane-1',
      branch: 'main',
    });

    await sidebar.writeFile('/repo/archive/spa/src/app.ts', 'next');

    expect(client.invalidations).toEqual([
      ['remote', 10, 'sidebar', 'ws-1', 'pane-1', 'main', 'file', '/repo', '/repo/archive/spa/src/app.ts'],
      ['remote', 10, 'sidebar', 'ws-1', 'pane-1', 'main', 'diff', '/repo', '/repo/archive/spa/src/app.ts', false],
      ['remote', 10, 'sidebar', 'ws-1', 'pane-1', 'main', 'git', '/repo'],
      ['remote', 10, 'sidebar', 'ws-1', 'pane-1', 'main', 'search', '/repo'],
    ]);
  });

  it('projects directory, graph, search, reads, and every sidebar mutation', async () => {
    const client = new TestQueryClient();
    const getFileTree = vi.fn(async (path: string) => ({
      name: 'repo',
      path,
      is_dir: true,
      children: [
        { name: 'z.txt', path: `${path}/z.txt`, is_dir: false },
        { name: 'src', path: `${path}/src`, is_dir: true, is_ignored: true, child_count: 2 },
        { name: 'A.txt', path: `${path}/A.txt`, is_dir: false, is_ignored: false, child_count: 0 },
      ],
    }));
    const gitStatus = vi.fn(async () => ({
      is_git_repo: true,
      current_branch: 'main',
      has_upstream: true,
      branches: ['main'],
      staged: [{ name: 'staged.ts', status: 'A' }],
      unstaged: [{ name: 'changed.ts', status: 'M' }],
      untracked: ['new.ts'],
      commits: [{ hash: 'head', msg: 'head', time: 'now', author: 'dev' }],
    }));
    const searchFiles = vi.fn(async () => [{ path: '/repo/src/a.ts', line: 2, column: 4, snippet: 'match' }]);
    const dp = makeProvider({ getFileTree, gitStatus, searchFiles });
    const sidebar = createWsSidebarProvider('/repo', dp, {
      queryClient: client,
      sessionId: 13,
      workspaceId: 'ws',
      paneId: 'pane',
      branch: 'main',
    });

    await expect(sidebar.listDir('/repo')).resolves.toEqual({
      path: '/repo',
      parent: null,
      entries: [
        { name: 'src', path: '/repo/src', is_dir: true, is_ignored: true, child_count: 2 },
        { name: 'A.txt', path: '/repo/A.txt', is_dir: false, is_ignored: false, child_count: 0 },
        { name: 'z.txt', path: '/repo/z.txt', is_dir: false, is_ignored: null, child_count: null },
      ],
    });
    await sidebar.refreshDir?.('/repo/src');
    await expect(sidebar.gitStatus()).resolves.toMatchObject({
      isGitRepo: true,
      files: expect.arrayContaining([
        { path: 'staged.ts', additions: 0, deletions: 0, status: 'A' },
        { path: 'new.ts', additions: 0, deletions: 0, status: '??' },
      ]),
    });
    await expect(sidebar.refreshGit?.()).resolves.toMatchObject({ currentBranch: 'main' });
    await expect(sidebar.gitGraph?.()).resolves.toEqual({
      branches: ['main'],
      commits: [{ hash: 'head', subject: 'head', author: 'dev', date: 'now' }],
    });
    await expect(sidebar.refreshGitGraph?.()).resolves.toEqual(expect.objectContaining({ branches: ['main'] }));
    await expect(sidebar.search?.('needle')).resolves.toEqual([
      { file: '/repo/src/a.ts', line: 2, column: 4, content: 'match' },
    ]);
    await expect(sidebar.readFile?.('/repo/a.ts')).resolves.toBe('content');

    await sidebar.gitStage?.(['staged.ts']);
    await sidebar.gitUnstage?.(['staged.ts']);
    await sidebar.gitCommit?.('message', true);
    await sidebar.gitPush?.(true);
    await expect(sidebar.gitDiff?.('src/a.ts')).resolves.toBe('');
    expect(dp.gitStage).toHaveBeenCalledWith('/repo', ['staged.ts']);
    expect(dp.gitUnstage).toHaveBeenCalledWith('/repo', ['staged.ts']);
    expect(dp.gitCommit).toHaveBeenCalledWith('/repo', 'message', true);
    expect(dp.gitPush).toHaveBeenCalledWith('/repo', true);
    expect(dp.gitDiffFile).toHaveBeenCalledWith('/repo', 'src/a.ts', false, undefined);
  });

  it('rechecks an explicit non-Git result on refresh without repeating ordinary probes', async () => {
    const gitStatus = vi.fn().mockResolvedValueOnce({is_git_repo:false}).mockResolvedValue({repo_root:'/repo',is_git_repo:true,staged:[],unstaged:[],untracked:[],commits:[]});
    const options={queryClient:new TestQueryClient(),sessionId:93};
    const sidebar=createWsSidebarProvider('/repo/src',makeProvider({gitStatus}),options);
    await expect(sidebar.gitStatus()).resolves.toMatchObject({isGitRepo:false});
    await sidebar.gitStatus();expect(gitStatus).toHaveBeenCalledOnce();
    await expect(sidebar.refreshGit?.()).resolves.toMatchObject({isGitRepo:true,repoRoot:'/repo'});
    await expect(createWsSidebarProvider('/repo/src',makeProvider({gitStatus}),options).gitStatus()).resolves.toMatchObject({isGitRepo:true});
    expect(gitStatus).toHaveBeenCalledTimes(2);
  });

  it('preserves the repository root and separates index and working previews across remounts', async () => {
    const dp=makeProvider({gitStatus:vi.fn(async()=>({repo_root:'/repo',staged:[],unstaged:[],untracked:[],commits:[]})),gitDiffFile:vi.fn(async(_root,_path,cached)=>cached?'INDEX':'WORKING')});
    const options={queryClient:new TestQueryClient(),sessionId:94};
    await createWsSidebarProvider('/repo/src',dp,options).gitStatus();
    const sidebar=createWsSidebarProvider('/repo/src',dp,options);
    await expect(sidebar.gitDiff('src/a',undefined,true)).resolves.toBe('INDEX');
    await expect(sidebar.gitDiff('src/a')).resolves.toBe('WORKING');
    await sidebar.gitDiff('src/a',undefined,true);
    expect(dp.gitDiffFile).toHaveBeenCalledTimes(2);
    await sidebar.gitStage?.(['src/a']);expect(dp.gitStage).toHaveBeenCalledWith('/repo/src',['/repo/src/a']);
    await sidebar.refreshDiff?.('src/a',undefined,true);expect(dp.gitDiffFile).toHaveBeenLastCalledWith('/repo/src','/repo/src/a',true,undefined);
  });

  it('explicit file/search refresh bypasses fresh snapshots and leaves normal reads warm', async () => {
    const dp=makeProvider();const sidebar=createWsSidebarProvider('/repo',dp,{queryClient:new TestQueryClient(),sessionId:95});
    await sidebar.readFile('/repo/a');await sidebar.readFile('/repo/a');expect(dp.readFile).toHaveBeenCalledOnce();
    await sidebar.refreshFile?.('/repo/a');expect(dp.readFile).toHaveBeenCalledTimes(2);
    await sidebar.search('needle');await sidebar.search('needle');expect(dp.searchFiles).toHaveBeenCalledOnce();
    await sidebar.refreshSearch?.('needle');expect(dp.searchFiles).toHaveBeenCalledTimes(2);
  });

  it('file save refreshes the same working comparison regardless of relative/absolute spelling', async () => {
    let working='OLD';const dp=makeProvider({gitDiffFile:vi.fn(async(_root,_path,cached)=>cached?'INDEX':working),writeFile:vi.fn(async()=>{working='NEW';})});
    const sidebar=createWsSidebarProvider('/repo',dp,{queryClient:new TestQueryClient(),sessionId:96});
    await expect(sidebar.gitDiff('src/a')).resolves.toBe('OLD');await expect(sidebar.gitDiff('src/a',undefined,true)).resolves.toBe('INDEX');
    await sidebar.writeFile('/repo/src/a','NEW');
    await expect(sidebar.gitDiff('src/a')).resolves.toBe('NEW');await expect(sidebar.gitDiff('src/a',undefined,true)).resolves.toBe('INDEX');
    expect(dp.gitDiffFile).toHaveBeenCalledTimes(3);
  });
});
