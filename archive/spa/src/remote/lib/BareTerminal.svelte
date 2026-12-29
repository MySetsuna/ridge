<script lang="ts">
  // B-lite 裸终端（terminal-bare）：ridge-next host 是裸终端 PTY，无 mux/RPC/
  // TOTP/workspace，desktop（+layout）与 mobile（CloudAuthScreen）共用本组件，
  // 识别 bare 后跳过 trust/TOTP/RPC 门直接渲染。
  //
  // 数据面：handle.onBareFrame 裸字节 → TerminalCanvas.feedUtf8（manager.feed）；
  // 键盘/粘贴经 TerminalCanvas 的 manager.onData → onStdin → handle.sendBareInput
  // 裸字节发出。渲染复用既有 TerminalCanvas/TerminalManager，不新造渲染器。
  //
  // resize 限制（遗留）：协议无 resize 通道，本地 grid 随容器 resize（
  // manager 本地 fit），但 host PTY 尺寸不变、无 SIGWINCH——host 按其固定
  // 尺寸输出，本地行列不一致时可能折行错位。待与 host 约定 caps resize
  // 控制帧后再接通，本组件不擅自加协议；状态栏展示本地行列便于排查。
  import { onDestroy, onMount } from 'svelte';
  import { t } from '$lib/i18n';
  import TerminalCanvas from './TerminalCanvas.svelte';
  import type {
    CloudControllerHandle,
    ControllerTransportInfo,
  } from '$lib/remote/cloud/cloudControllerBoot';
  import type { CloudConnectionState } from '@ridge/remote';

  let { handle, connState, transport, error = '' }: {
    handle: CloudControllerHandle;
    connState: CloudConnectionState;
    transport: ControllerTransportInfo | null;
    error?: string;
  } = $props();

  let term: ReturnType<typeof TerminalCanvas> | undefined = $state();
  let rows = $state(0);
  let cols = $state(0);
  let userDisconnected = $state(false);

  // TerminalCanvas attach（wasm kernel 就绪）前 manager.feed 会丢帧，故挂载前
  // 的裸字节先在本地排队，由 onDrainPending 在 attach 完成后一次性回放；
  // 之后直达 feedUtf8。boot 层无订阅者缓冲（组件挂载前到达的帧）一并合并，
  // 顺序：boot 缓冲（更早）→ 本地队列。
  let drained = false;
  const queued: Uint8Array[] = [];
  let unsub: (() => void) | null = null;

  onMount(() => {
    unsub = handle.onBareFrame((bytes) => {
      if (drained && term) term.feedUtf8(bytes);
      else queued.push(bytes);
    });
  });
  onDestroy(() => unsub?.());

  function drainPending(): Uint8Array[] {
    drained = true;
    const frames = [...handle.drainBareFrames(), ...queued];
    queued.length = 0;
    return frames;
  }

  const statusKey = $derived(
    userDisconnected || connState === 'disconnected'
      ? 'main.bareDisconnected'
      : connState === 'connected'
        ? 'main.bareConnected'
        : connState === 'error'
          ? 'main.bareError'
          : 'main.bareConnecting',
  );
  const transportLabel = $derived(
    transport ? `${transport.transport} · ${transport.mode}` : 'wss-relay · terminal-bare',
  );

  function disconnect() {
    userDisconnected = true;
    handle.disconnect();
  }

  function reconnect() {
    if (userDisconnected) {
      // 主动断开已释放 boot 句柄（token 刷新/前台监听一并回收），
      // 重新连接走整页重载重新 boot，避免半活句柄。
      location.reload();
      return;
    }
    handle.reconnect();
  }
</script>

<div class="bare">
  <header class="bare-bar">
    <span class="dot" class:on={connState === 'connected' && !userDisconnected}></span>
    <span class="title">{$t('main.bareTitle')} · {handle.hostDevice}</span>
    <span class="meta">{$t(statusKey)} · {transportLabel}{#if cols > 0} · {cols}×{rows}{/if}</span>
    <span class="spacer"></span>
    {#if connState !== 'connected' || userDisconnected}
      <button onclick={reconnect}>{$t('main.bareReconnect')}</button>
    {/if}
    {#if !userDisconnected}
      <button onclick={disconnect}>{$t('main.bareDisconnect')}</button>
    {/if}
  </header>
  {#if error && connState !== 'connected'}
    <p class="bare-error">{error}（transport: {transportLabel}）</p>
  {/if}
  <div class="bare-term">
    <TerminalCanvas
      bind:this={term}
      paneId="bare"
      workspaceId="bare-terminal"
      onStdin={(_pane, data) => { handle.sendBareInput(data); }}
      onResize={(_pane, r, c) => { rows = r; cols = c; }}
      onDrainPending={drainPending}
    />
  </div>
</div>

<style>
  .bare { position: fixed; inset: 0; display: flex; flex-direction: column; background: var(--rg-bg, #0d1117); color: var(--rg-fg, #e6edf3); }
  .bare-bar { display: flex; align-items: center; gap: 8px; padding: 8px 12px; padding-top: max(8px, env(safe-area-inset-top)); font-size: 13px; border-bottom: 1px solid var(--rg-border-bright, #30363d); }
  .dot { width: 8px; height: 8px; border-radius: 50%; background: var(--rg-ansi-red, #f85149); flex: none; }
  .dot.on { background: var(--rg-ansi-green, #2ea043); }
  .title { font-weight: 600; white-space: nowrap; }
  .meta { color: var(--rg-fg-muted, #8b949e); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .spacer { flex: 1; }
  .bare-bar button { padding: 4px 12px; border-radius: 6px; border: 1px solid var(--rg-border-bright, #30363d); background: var(--rg-surface, #161b22); color: var(--rg-fg, #e6edf3); font-size: 13px; cursor: pointer; }
  .bare-error { margin: 0; padding: 8px 12px; color: var(--rg-ansi-red, #f85149); font-size: 13px; }
  .bare-term { flex: 1; min-height: 0; position: relative; }
</style>
