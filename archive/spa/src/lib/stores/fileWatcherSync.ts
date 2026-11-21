// archive/spa/src/lib/stores/fileWatcherSync.ts
//
// Glue between the filesystem watcher (backend) and the explorer + editor
// stores (frontend). Lives outside both stores so neither has to know about
// the other.
//
// Two responsibilities:
//
//  1. Compute the union of paths the user cares about (explorer column cwds
//     + open editor files that fall outside any column root) and send them
//     to the backend via `start_watching_paths`. Re-runs whenever either
//     store changes; signature-compares to avoid redundant IPC.
//
//  2. Receive `fs-changed` events, coalesce per-root over a short window,
//     and fan out to (a) the explorer (`refreshColumnsCovering`) and
//     (b) the editor (`handleExternalChange` per path).
//
// Initialised once from `+page.svelte`. Subsequent calls are no-ops.

import { get } from 'svelte/store';
import { invoke, isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { bridge } from '$lib/transport/tauriShim/bridge';
import { showToast } from './toast';
import {
	fileExplorerStore,
	refreshColumnsCovering,
	pruneStaleExpandedPaths,
} from './fileExplorer';
import { fileEditorStore } from './fileEditor';
import { onFsChange, isRecentlyWritten, type FsChangedPayload } from './fsEvents';
import { trimTrailingSeparators } from '$lib/utils/path';

interface WatchSpec {
	path: string;
	recursive: boolean;
}

let inited = false;

// ─── Watcher-spec sync ──────────────────────────────────────────────────────

let lastSentSig = '';
let syncTimer: ReturnType<typeof setTimeout> | null = null;
let syncInFlight = false;
let syncPending = false;
const SYNC_COALESCE_MS = 100;

function normalize(p: string): string {
	return p.replaceAll('\\', '/');
}

function isUnder(child: string, parent: string): boolean {
	const c = trimTrailingSeparators(normalize(child));
	const p = trimTrailingSeparators(normalize(parent));
	if (c === p) return true;
	return c.startsWith(p + '/');
}

function computeSpecs(): WatchSpec[] {
	const explorer = get(fileExplorerStore);
	const editor = get(fileEditorStore);

	// Step 1: every column cwd is a recursive root. Dedupe by path.
	const recursiveRoots = new Set<string>();
	for (const col of explorer.columns) {
		recursiveRoots.add(normalize(col.cwd));
	}

	// Step 2: any open file not under a recursive root needs its own
	// non-recursive watch. Diff tabs and image tabs are skipped.
	const fileRoots = new Set<string>();
	for (const f of editor.openFiles) {
		if (f.diffArgs) continue;
		const p = normalize(f.path);
		let covered = false;
		for (const root of recursiveRoots) {
			if (isUnder(p, root)) {
				covered = true;
				break;
			}
		}
		if (!covered) fileRoots.add(p);
	}

	const specs: WatchSpec[] = [];
	for (const p of recursiveRoots) specs.push({ path: p, recursive: true });
	for (const p of fileRoots) specs.push({ path: p, recursive: false });
	specs.sort((a, b) => a.path.localeCompare(b.path));
	return specs;
}

function scheduleSync(): void {
	if (syncTimer) return;
	syncTimer = setTimeout(() => {
		syncTimer = null;
		if (syncInFlight) { syncPending = true; return; }
		const specs = computeSpecs();
		const sig = JSON.stringify(specs);
		if (sig === lastSentSig) return;
		lastSentSig = sig;
		if (!isTauri()) return;
		syncInFlight = true;
		invoke('start_watching_paths', { roots: specs }).catch((e) => {
			// Don't keep the cached signature on failure — next change should retry.
			lastSentSig = '';
			console.warn('start_watching_paths failed', e);
			showToast(`文件监听未确认：${String(e)}`, 'error');
		}).finally(() => {
			syncInFlight = false;
			if (syncPending) { syncPending = false; scheduleSync(); }
		});
	}, SYNC_COALESCE_MS);
}

// ─── Refresh fan-out ────────────────────────────────────────────────────────

const REFRESH_DEBOUNCE_MS = 250;
const refreshTimers = new Map<string, ReturnType<typeof setTimeout>>();
const pendingPaths = new Map<string, Set<string>>();
const COALESCED_TOKEN = '__coalesced__';

// Global debounce: when many fs events arrive in a short window (e.g. git
// checkout), the global timer accumulates all pending roots and flushes them
// in one batch after activity settles.
const GLOBAL_REFRESH_DEBOUNCE_MS = 300;
let globalRefreshTimer: ReturnType<typeof setTimeout> | null = null;

function parentDirOf(p: string): string {
	const norm = normalize(p);
	const idx = norm.lastIndexOf('/');
	return idx > 0 ? norm.slice(0, idx) : norm;
}

function idleRun(cb: () => void): void {
	if (typeof requestIdleCallback === 'function') {
		requestIdleCallback(cb, { timeout: 500 });
	} else {
		setTimeout(cb, 0);
	}
}

function handleFsChange(payload: FsChangedPayload): void {
	const { root, paths, coalesced } = payload;
	let bag = pendingPaths.get(root);
	if (!bag) {
		bag = new Set();
		pendingPaths.set(root, bag);
	}
	if (coalesced) {
		bag.add(COALESCED_TOKEN);
	} else {
		// Drop paths Ridge itself just wrote — they're round-tripped saves, not
		// external changes. The file tree doesn't care about pure content edits
		// (existence/listing didn't change) and the editor explicitly silences
		// these in `handleExternalChange` too, so dropping early saves work.
		for (const p of paths) {
			if (!isRecentlyWritten(p)) bag.add(p);
		}
		if (bag.size === 0) {
			pendingPaths.delete(root);
			return;
		}
	}
	if (refreshTimers.has(root)) return;
	refreshTimers.set(
		root,
		setTimeout(() => runRefresh(root), REFRESH_DEBOUNCE_MS)
	);

	// Global debounce: reset on every event; only fires after activity
	// settles for GLOBAL_REFRESH_DEBOUNCE_MS. When it fires, cancel all
	// per-root timers and flush their roots in one batch.
	if (globalRefreshTimer) clearTimeout(globalRefreshTimer);
	globalRefreshTimer = setTimeout(() => {
		globalRefreshTimer = null;
		for (const [r, timer] of refreshTimers) {
			clearTimeout(timer);
			runRefresh(r);
		}
		refreshTimers.clear();
	}, GLOBAL_REFRESH_DEBOUNCE_MS);
}

function runRefresh(root: string): void {
	refreshTimers.delete(root);
	const bag = pendingPaths.get(root);
	pendingPaths.delete(root);
	if (!bag) return;

	idleRun(() => {
		if (bag.has(COALESCED_TOKEN)) {
			void refreshColumnsCovering(root);
			bag.delete(COALESCED_TOKEN);
		}
		// Collect parent dirs for the explorer; each unique dir → one column
		// reload (refreshColumnsCovering itself is multi-column aware).
		const dirs = new Set<string>();
		for (const p of bag) dirs.add(parentDirOf(p));
		for (const dir of dirs) {
			void refreshColumnsCovering(dir);
		}
		// Editor cares about file-level changes — feed each path through.
		for (const p of bag) {
			void fileEditorStore.handleExternalChange(p);
		}
	});
}

function scheduleStalePrune(): void {
	setTimeout(() => {
		idleRun(() => {
			pruneStaleExpandedPaths().catch((error) => {
				console.warn('[file-watcher] stale-path prune failed', error);
			});
			scheduleStalePrune();
		});
	}, 300_000);
}

// ─── Init ───────────────────────────────────────────────────────────────────

/**
 * Wire up filesystem-watcher sync. Call once at app boot (e.g. from
 * `+page.svelte`'s `onMount`). Subsequent calls are no-ops.
 */
export function initFileWatcherSync(): void {
	if (inited) return;
	inited = true;

	fileExplorerStore.subscribe(() => scheduleSync());
	fileEditorStore.subscribe(() => scheduleSync());
	onFsChange(handleFsChange);
    bridge.onReady(() => {lastSentSig='';scheduleSync();});
    void listen<{root:string;error:string}>('fs-watch-error',event => {
        lastSentSig='';
        showToast(`${event.payload.root}: ${event.payload.error}`,'error');
    }).catch(error => console.warn('file watch failure subscription failed',error));

	// ─── Periodic stale expanded-path pruning ───────────────────────────
	// Every 5 minutes during idle, verify depth>1 expanded paths against
	// the filesystem and remove those that no longer exist. This is a
	// safety net — the primary cleanup path is collapseOnLoadError in
	// FileTree (triggered when a user tries to expand a deleted directory).
	scheduleStalePrune();
}
