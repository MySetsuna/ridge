<script lang="ts">
  // B-lite 裸终端（terminal-bare）：ridge-next host 是裸终端 PTY，无 mux/RPC/
  // TOTP/workspace，desktop（+layout）与 mobile（CloudAuthScreen）共用本组件，
  // 识别 bare 后跳过 trust/TOTP/RPC 门直接渲染。
  //
  // 数据面：handle.onBareFrame 裸字节 → TerminalCanvas.feedUtf8（manager.feed）；
  // 键盘/粘贴经 TerminalCanvas 的 manager.onData → onStdin → handle.sendBareInput
  // 裸字节发出。渲染首选既有 TerminalCanvas/TerminalManager（WebGPU/WebGL2）。
  //
  // GPU 兜底：WebGPU 与 WebGL2 都不可用（云端浏览器/无 GPU 沙箱实测
  // WEBGPU_INIT_FAILED 黑屏），或 GPU attach 初始化失败时，自动降级 DOM
  // 文本终端（bareTerminalFallback.AnsiTextBuffer）：剥离 ANSI 按行呈现，
  // 键盘/粘贴编码回 PTY 字节，保证可读可输入、不黑屏。预检在挂载
  // TerminalCanvas 前完成；attach 失败切换时回放最近原始帧不丢输出。
  //
  // resize 限制（遗留）：协议无 resize 通道，本地 grid 随容器 resize（
  // manager 本地 fit），但 host PTY 尺寸不变、无 SIGWINCH——host 按其固定
  // 尺寸输出，本地行列不一致时可能折行错位。待与 host 约定 caps resize
  // 控制帧后再接通，本组件不擅自加协议；状态栏展示本地行列便于排查。
  // 文本兜底模式同样无 resize 通道，行宽随容器自然折行。
  import { onDestroy, onMount } from 'svelte';
  import { t } from '$lib/i18n';
  import TerminalCanvas from './TerminalCanvas.svelte';
  import {
    AnsiTextBuffer,
    encodeFallbackKey,
    gpuTerminalUsable,
    probeGpuTerminalSupport,
  } from './bareTerminalFallback';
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

  // 渲染模式：probing 期间不挂 TerminalCanvas（帧先排队），预检后二选一。
  let renderMode = $state<'probing' | 'gpu' | 'text'>('probing');
  const textBuffer = new AnsiTextBuffer();
  let textContent = $state('');
  let textEl: HTMLDivElement | undefined = $state();

  // TerminalCanvas attach（wasm kernel 就绪）前 manager.feed 会丢帧，故挂载前
  // 的裸字节先在本地排队，由 onDrainPending 在 attach 完成后一次性回放；
  // 之后直达 feedUtf8。boot 层无订阅者缓冲（组件挂载前到达的帧）一并合并，
  // 顺序：boot 缓冲（更早）→ 本地队列。
  let drained = false;
  const queued: Uint8Array[] = [];
  let unsub: (() => void) | null = null;

  // 最近原始帧环（有界）：GPU attach 失败降级文本时回放，避免输出丢失。
  const REPLAY_CAP_BYTES = 512 * 1024;
  const replay: Uint8Array[] = [];
  let replayBytes = 0;
  function recordReplay(bytes: Uint8Array): void {
    replay.push(bytes);
    replayBytes += bytes.length;
    while (replayBytes > REPLAY_CAP_BYTES && replay.length > 1) {
      replayBytes -= replay.shift()!.length;
    }
  }

  function feedText(bytes: Uint8Array): void {
    textBuffer.feed(bytes);
    textContent = textBuffer.toString();
  }

  function switchToText(): void {
    if (renderMode === 'text') return;
    renderMode = 'text';
    // boot 缓冲 + 已排队/已喂 GPU 的帧统一从 replay 回放（顺序即到达序；
    // boot 缓冲在 drainPending/预检时已并入 replay 头部，见下）。
    for (const frame of replay) feedText(frame);
    queued.length = 0;
    drained = true;
    requestAnimationFrame(() => textEl?.focus());
  }

  onMount(() => {
    unsub = handle.onBareFrame((bytes) => {
      recordReplay(bytes);
      if (renderMode === 'text') feedText(bytes);
      else if (drained && term) term.feedUtf8(bytes);
      else queued.push(bytes);
    });
    void (async () => {
      const probe = await probeGpuTerminalSupport();
      if (gpuTerminalUsable(probe)) {
        renderMode = 'gpu';
      } else {
        // boot 层缓冲帧（订阅前到达）补进 replay 头部再降级回放。
        const bootFrames = handle.drainBareFrames();
        for (let i = bootFrames.length - 1; i >= 0; i -= 1) {
          replay.unshift(bootFrames[i]);
          replayBytes += bootFrames[i].length;
        }
        switchToText();
      }
    })();
  });
  onDestroy(() => unsub?.());

  function drainPending(): Uint8Array[] {
    drained = true;
    const bootFrames = handle.drainBareFrames();
    // boot 帧更早：并入 replay 头部，供可能的降级回放保持顺序。
    for (let i = bootFrames.length - 1; i >= 0; i -= 1) {
      replay.unshift(bootFrames[i]);
      replayBytes += bootFrames[i].length;
    }
    const frames = [...bootFrames, ...queued];
    queued.length = 0;
    return frames;
  }

  // 文本模式自动滚到底。
  $effect(() => {
    void textContent;
    if (renderMode === 'text' && textEl) textEl.scrollTop = textEl.scrollHeight;
  });

  function onTextKeydown(e: KeyboardEvent): void {
    const bytes = encodeFallbackKey(e);
    if (!bytes) return;
    e.preventDefault();
    handle.sendBareInput(bytes);
  }

  function onTextPaste(e: ClipboardEvent): void {
    const text = e.clipboardData?.getData('text');
    if (!text) return;
    e.preventDefault();
    handle.sendBareInput(new TextEncoder().encode(text));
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
    <span class="meta">{$t(statusKey)} · {transportLabel}{#if renderMode === 'text'} · text{/if}{#if cols > 0} · {cols}×{rows}{/if}</span>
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
    {#if renderMode === 'gpu'}
      <TerminalCanvas
        bind:this={term}
        paneId="bare"
        workspaceId="bare-terminal"
        onStdin={(_pane, data) => { handle.sendBareInput(data); }}
        onResize={(_pane, r, c) => { rows = r; cols = c; }}
        onDrainPending={drainPending}
        onAttachError={() => switchToText()}
      />
    {:else if renderMode === 'text'}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div
        class="bare-text"
        bind:this={textEl}
        tabindex="0"
        role="textbox"
        aria-label="terminal"
        onkeydown={onTextKeydown}
        onpaste={onTextPaste}
        onclick={() => textEl?.focus()}
      ><pre>{textContent}<span class="cursor">▊</span></pre></div>
    {/if}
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
  .bare-text { position: absolute; inset: 0; overflow-y: auto; padding: 8px 10px; outline: none; cursor: text; }
  .bare-text pre { margin: 0; font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; font-size: 13px; line-height: 1.45; white-space: pre-wrap; word-break: break-all; color: var(--rg-fg, #e6edf3); }
  .bare-text .cursor { opacity: 0.7; animation: bare-blink 1.1s steps(1) infinite; }
  @keyframes bare-blink { 50% { opacity: 0; } }
</style>
