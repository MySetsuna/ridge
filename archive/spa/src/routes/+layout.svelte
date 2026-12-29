<!-- archive/spa/src/routes/+layout.svelte -->
<script lang="ts">
  import '../app.css';
  import { browser, dev } from '$app/environment';
  import DevIssueDialog from '$lib/components/DevIssueDialog.svelte';
  import HitlApprovalModal from '$lib/teammate/HitlApprovalModal.svelte';
  import { setTransport } from '$lib/transport';
  import { TauriDataProvider } from '$lib/transport/tauri';
  import { presentationSession } from '$lib/transport/presentationSession';
  import { onMount } from 'svelte';
  import { clearRemoteToken, readRemoteToken, writeRemoteToken } from '../remote/lib/remoteSession';
  import { t, tr } from '$lib/i18n';
  import { invoke } from '@tauri-apps/api/core';
  import { startNativePresentationLifecycle } from '$lib/transport/nativePresentationLifecycle';
  import { startTotpIdentitySync } from '$lib/remote/totpIdentitySync';
  import { startCloudHostProjection } from '$lib/remote/cloud/cloudHostStore';
  import { cloudAuth as cloudAuthStore } from '@ridge/remote/shared/cloud/auth';
  import { BASE_DOMAIN, cloudHttpScheme } from '@ridge/remote/shared/cloud/apiClient';
  import { remoteBootMode } from '$lib/remote/remoteBootMode';
  import { QueryClient, QueryClientProvider } from '@tanstack/svelte-query';

  // §web-remote: when the desktop SPA is served to a plain browser by the LAN
  // remote server, `@tauri-apps/api/*` is aliased to the shims in
  // $lib/transport/tauriShim and this flag is defined `true` by the build (see
  // vite.config.js). In the normal Tauri build the flag is undefined, the whole
  // branch tree-shakes away, and behaviour is unchanged.
  const WEB_REMOTE = import.meta.env.RIDGE_WEB_REMOTE === true;
  const NATIVE_RUNTIME = import.meta.env.RIDGE_NATIVE_RUNTIME === true;

  // §独立窗口：弹出的编辑器窗口以 ?win=editor 加载同一 SPA，但只渲染 <EditorWindow>
  // （= 铺满窗口的文件编辑器），不跑主应用（+page）的终端/工作区重型初始化。
  const editorWindow =
    browser && new URLSearchParams(window.location.search).get('win') === 'editor';

  // §perf 懒挂载 EditorWindow：
  // EditorWindow → FileEditor → monaco-editor (~3.77 MB)，原随顶层 import 进入
  // layout 首屏 eager chunk。改为 ?win=editor 时动态 import，正常主窗口永不加载 monaco。
  let EditorWindowComp = $state<import('svelte').Component<Record<string, never>> | null>(null);
  $effect(() => {
    if (editorWindow && !EditorWindowComp) {
      void import('$lib/components/EditorWindow.svelte').then((m) => {
        EditorWindowComp = m.default;
      });
    }
  });

  // §redirect-loop 止血：租户子域 boot 失败回主域登录的「已回跳」计数（per-tab，
  // sessionStorage 跨子域↔主域同标签往返保留）。第二次仍失败即停在子域显式报错，
  // 不再无限回跳（apex⇄子域死循环的客户端一端）。connected 时清零。
  const TENANT_BOUNCE_KEY = 'ridge_tenant_login_bounce';
  const WEB_REMOTE_READY_TIMEOUT_MS = 10_000;

  // Auth/connect state for the web-remote gate. `ready` blocks the page outlet
  // until the bridge is attached, so the desktop UI never calls `invoke()`
  // before the WS is live.
  let { children } = $props();
  // Shared-workspace panels use the Query-backed sidebar provider. Keep one
  // client at the desktop layout boundary so nested panels always have context.
  const queryClient = new QueryClient({
    defaultOptions: { queries: { refetchOnWindowFocus: false, retry: 0 } },
  });
  // B-lite 裸终端（terminal-bare）：host 无 mux/RPC/TOTP 时跳过 trust/TOTP/
  // workspace 门直接渲染 BareTerminal（懒加载，避免 TerminalCanvas/manager
  // 进桌面首屏 bundle）。bareMode 闩锁：断线重连期间保持，直到 connected
  // 证明对端已回到 mux 才解除并走既有门控。
  let bareMode = $state(false);
  let bareState = $state<import('@ridge/remote').CloudConnectionState>('connecting');
  let bareTransport = $state<import('$lib/remote/cloud/cloudControllerBoot').ControllerTransportInfo | null>(null);
  let BareTerminalComp = $state<import('svelte').Component<{
    handle: import('$lib/remote/cloud/cloudControllerBoot').CloudControllerHandle;
    connState: import('@ridge/remote').CloudConnectionState;
    transport: import('$lib/remote/cloud/cloudControllerBoot').ControllerTransportInfo | null;
    error?: string;
  }> | null>(null);
  $effect(() => {
    if (bareMode && !BareTerminalComp) {
      void import('../remote/lib/BareTerminal.svelte').then((m) => {
        BareTerminalComp = m.default;
      });
    }
  });
  let ready = $state(!WEB_REMOTE && !NATIVE_RUNTIME);
  let phase = $state('connecting'); // 'connecting' | 'need-code' | 'need-totp' | 'error'
  let code = $state('');
  let errorMsg = $state('');
  let loading = $state(false);
  // JOB1: when the verify fetch fails opaquely on an HTTPS origin we surface a
  // cert-trust hint + a "/ridge-ca.crt" download link instead of a bare
  // "网络错误". An opaque `fetch` rejection on a self-signed HTTPS origin is
  // almost always ERR_CERT_* — the same-origin call is blocked even though the
  // user clicked through the page-load warning. The browser never exposes the
  // cert reason to JS, so we infer it from the protocol.
  let showCertHint = $state(false);

  const registerServiceWorker = () => {
    if ('serviceWorker' in navigator) {
      navigator.serviceWorker.register('/service-worker.js').catch(() => {});
    }
  };

  onMount(() => {
    const stopNativeLifecycle = WEB_REMOTE ? () => {} : startNativePresentationLifecycle();
    if (NATIVE_RUNTIME) {
      const session = presentationSession(
        async () => {
          const [{ connectPresentationRuntime }, { bridge }] = await Promise.all([
            import('$lib/transport/runtimeClient'), import('$lib/transport/tauriShim/bridge'),
          ]);
          return { ...await connectPresentationRuntime(), bridge };
        },
        runtime => {
          runtime.bridge.attach(runtime.transport, { useGlobalWorkspace: false });
          const stopCloudProjection = startCloudHostProjection();
          setTransport(new TauriDataProvider());
          const stop = runtime.connection.onStateChange(state => {
            if (state === 'error') {
              ready = false;
              phase = 'error';
              errorMsg = runtime.connection.lastFailure()?.message ?? 'Runtime connection failed';
            }
          });
          return () => { stopCloudProjection(); stop(); runtime.bridge.detach(); };
        },
        error => {
          if (error) { errorMsg = error instanceof Error ? error.message : 'Runtime attach failed'; phase = 'error'; }
          else ready = true;
        },
      );
      const attach = () => { ready = false; phase = 'connecting'; errorMsg = ''; void session.start(); };
      retryConnection = attach;
      attach();
      return () => { session.dispose(); stopNativeLifecycle(); };
    }
    if (!WEB_REMOTE) {
      setTransport(new TauriDataProvider());
      // §独立窗口：弹出的编辑器窗口只需 transport（让 invoke 可用），跳过 TOTP 身份同步
      // 等主窗口职责，避免第二个窗口里重复运行。
      if (editorWindow) return stopNativeLifecycle;
      const stopCloudProjection = startCloudHostProjection();
      // §totp-persist：仅真实桌面 host 同步登录态→TOTP 种子（web-remote 已被
      // WEB_REMOTE 分支排除，不会到这）。
      const stopTotpSync = startTotpIdentitySync(invoke, cloudAuthStore);
      return () => {
        stopNativeLifecycle();
        stopCloudProjection();
        stopTotpSync();
      };
    }
    // §sw-early-register：进 web-remote 页即注册 service-worker，与鉴权解耦（对齐移动端
    // main.ts 的 immediate 注册）。静态壳（_app/immutable，含 Monaco）的预缓存 +
    // version-gate 自更新不依赖是否连上 host——未连上 / host 离线 / 卡登录时 `ready` 永不为
    // true，此处若不提前注册则 SW 永不安装，缓存与自更新全失效。注册幂等，下游接线成功路径
    // 不再重复调用。务必只在此 WEB_REMOTE 路径注册（Tauri 分支已早 return，不应有 SW）。
    registerServiceWorker();
    // Transport selection happens before any request. A desktop bundle served
    // by rdg/LAN must not wait for the public cookie bootstrap before opening
    // its same-origin TOTP/session WebSocket.
    if (remoteBootMode(location.host, location.search, BASE_DOMAIN) === 'lan') {
      void startWebRemoteBoot();
    } else {
      void startCloudControllerBootMode();
    }
  });

  // Cloud controller boot: bootCloudControllerFromUrl tries both URL query
  // params and hostname-based tenant detection; wires the controller WebRTC
  // provider → L1 adapter → bridge → DataProvider internally; flips `ready`
  // once the relay/WebRTC/E2EE handshake reaches `connected`.
  //
  // 回退策略：
  // - 租户域名（`{device}-{username}.9527127.xyz`）上 cloud 接线失败
  //   （无 user token / host 不在线）→ 重定向到 `9527127.xyz` 登录/激活
  // - 主域名上 cloud 接线失败 → 回退 LAN TOTP 流程
  async function startCloudControllerBootMode() {
    const { bootCloudControllerFromUrl, parseCloudControllerHostname } =
      await import('$lib/remote/cloud/cloudControllerBoot');
    // 父域 cookie bootstrap（设计 2026-06-12-cloud-domain-sso）：用父域 `ridge_sso` cookie
    // 换短 access token、seed 登录态（替代旧 `#token` 跨子域握手）。失败仅返回 false，由下方
    // boot 失败回退（租户子域回主域登录 / 主域回退 LAN）统一处理。
    const { bootstrapFromCookie } = await import('@ridge/remote/shared/cloud/auth');
    // 返回值 = 父域 ridge_sso cookie 是否有效（成功换出 access token）。失败 = cookie 缺失/失效。
    const hadSession = await bootstrapFromCookie();
    // §fast-fail-A: 租户子域 + 无有效会话 → 立即跳登录，不等 WebRTC 超时（避免用户看到长时间
    // "连接中"后才报错）。走相同 bounce-guard 逻辑防止 apex⇄子域死循环。
    if (!hadSession && parseCloudControllerHostname(location.hostname)) {
      let bounced = 0;
      try { bounced = parseInt(sessionStorage.getItem(TENANT_BOUNCE_KEY) || '0', 10) || 0; } catch { /* ignore */ }
      if (bounced >= 1) {
        // 已回跳过且仍无会话 → 停在子域显式报错，不再循环。
        try { sessionStorage.removeItem(TENANT_BOUNCE_KEY); } catch { /* ignore */ }
        phase = 'error';
        errorMsg = tr('main.remoteGateErrTenantLoginStuck');
        return;
      }
      phase = 'error';
      errorMsg = tr('main.remoteGateErrNotLoggedIn');
      try { sessionStorage.setItem(TENANT_BOUNCE_KEY, String(bounced + 1)); } catch { /* ignore */ }
      const scheme = cloudHttpScheme(BASE_DOMAIN);
      window.location.replace(`${scheme}://${BASE_DOMAIN}/?redirect=${encodeURIComponent(location.href)}`);
      return;
    }
    phase = 'connecting';
    const handle = bootCloudControllerFromUrl(location.search, {
      onTransport: (info) => {
        bareTransport = info;
        if (info.mode === 'terminal-bare') {
          // 裸终端 host：跳过 trust/TOTP/workspace 门，直接 ready 渲染裸终端。
          bareMode = true;
          ready = false;
          errorMsg = '';
          loading = false;
        }
      },
      onState: (s) => {
        bareState = s;
        if (bareMode && handle?.isTerminalBare()) {
          // bare 形态：连接状态只驱动 BareTerminal 状态栏/重连 UI，
          // 不跑 tryTrustGrant/TOTP（control 帧会被打进 PTY）。
          if (s === 'connected') {
            try { sessionStorage.removeItem(TENANT_BOUNCE_KEY); } catch { /* ignore */ }
            errorMsg = '';
            loading = false;
          }
          return;
        }
        if (bareMode && s === 'connected') {
          // 重连落到 mux host：解除 bare 闩锁，落回既有 trust/TOTP 门。
          bareMode = false;
        }
        if (s === 'connected') {
          // §4 云端 TOTP 二次验证：连上（E2EE 完成）后验证通过才标记 ready（驱动桌面 UI）。
          // 接线成功（鉴权 + WebRTC OK）→ 清掉回跳计数，下次刷新从零开始。
          try { sessionStorage.removeItem(TENANT_BOUNCE_KEY); } catch { /* ignore */ }
          errorMsg = '';
          loading = false;
          // §7.4 信任授权优先：若 host 已记录本机控制器公钥（受信设备），静默握手通过即
          // 跳过 TOTP（host 端经握手已打开 §4 verified 门）。trust-grant 不可用 → 直接
          // 提示手输 TOTP；不再缓存 6 位 code（§v0.1.91：TOTP 仅首次认证 / grant 失效
          // 后重新认证，sessionStorage 6 位 OTP 是把 RFC 6238 30s 寿命延伸到跨刷新）。
          if (handle) {
            handle.tryTrustGrant().then((trusted) => {
              if (trusted) {
                ready = true;
              } else {
                // trust-grant 不可用 → 落到手动 TOTP 门控。host 不识别 trust-grant
                // 或 grant 已撤销都会到这里。
                ready = false;
                phase = 'need-totp';
              }
            }).catch(() => {
              // trust-grant 异常 → 同样落到手动 TOTP。
              ready = false;
              phase = 'need-totp';
            });
          } else {
            ready = false;
            phase = 'need-totp';
          }
        } else if (s === 'error') {
          phase = 'error';
          errorMsg = errorMsg || tr('main.remoteGateErrCloud');
        }
      },
      onError: (msg, code) => {
        // §fast-fail-B: 信令 WS relay 上报稳定 error code（§5）→ 用户可读提示。
        // 未知 code / 无 code 时降级到服务端的 msg（已脱敏），最终兜底显示通用云错误。
        if (!bareMode) phase = 'error';
        if (code === 'USERNAME_MISMATCH') errorMsg = tr('main.remoteGateErrUsernameMismatch');
        else if (code === 'DEVICE_NOT_OWNED') errorMsg = tr('main.remoteGateErrDeviceNotOwned');
        else if (code === 'DEVICE_PARKED') errorMsg = tr('main.remoteGateErrDeviceParked');
        else if (code === 'NOT_PREMIUM') errorMsg = tr('main.remoteGateErrNotPremium');
        else errorMsg = msg || tr('main.remoteGateErrCloud');
        // 错误文案标注 transport，便于区分 WebRTC / WSS relay / 裸终端故障。
        if (bareTransport) {
          errorMsg = `${errorMsg}（transport: ${bareTransport.transport} · ${bareTransport.mode}）`;
        }
      },
    }, location.hostname);
    cloudHandle = handle;
    if (!handle) {
      // 租户域名上接线失败 → (重新)登录拿 cookie；但要防 apex⇄子域死循环。
      if (parseCloudControllerHostname(location.hostname)) {
        // bootCloudControllerFromUrl 仅在缺 userToken/username（即 cookie 无效）时返回 null；
        // host 离线是返回句柄后经 onState('error')，不会到这。
        // 止血：①已回跳过一次仍失败，或 ②本就有有效 cookie 却仍接线失败（多半是 host 离线/
        // 未设用户名而非鉴权）→ 停在子域显式报错，别再无限回跳。
        let bounced = 0;
        try { bounced = parseInt(sessionStorage.getItem(TENANT_BOUNCE_KEY) || '0', 10) || 0; } catch { /* ignore */ }
        if (bounced >= 1 || hadSession) {
          try { sessionStorage.removeItem(TENANT_BOUNCE_KEY); } catch { /* ignore */ }
          phase = 'error';
          errorMsg = tr('main.remoteGateErrTenantLoginStuck');
          return;
        }
        try { sessionStorage.setItem(TENANT_BOUNCE_KEY, String(bounced + 1)); } catch { /* ignore */ }
        // 回主域名登录/激活。用配置的 BASE_DOMAIN（debug 包烘焙为 localhost:5001），
        // 不再硬编码生产域名——否则 dev 下租户子域 boot 失败会被踢去生产站。
        const scheme = cloudHttpScheme(BASE_DOMAIN);
        window.location.replace(`${scheme}://${BASE_DOMAIN}/?redirect=${encodeURIComponent(location.href)}`);
        return;
      }
      // 主域名上非 cloud 模式 → 回退 LAN TOTP。
      void startWebRemoteBoot();
    }
  }

  async function startWebRemoteBoot() {
    const { RemoteConnection, getRemoteDeviceId } = await import('@ridge/remote');
    const { bridge } = await import('$lib/transport/tauriShim/bridge');
    const { createLanWsTransport } = await import('@ridge/remote');
    const conn = new RemoteConnection();
    let connectAttempt = 0;

    const host = location.hostname;
    const port = parseInt(location.port) || (location.protocol === 'https:' ? 443 : 80);

    const finish = async (attempt: number) => {
      if (attempt !== connectAttempt) return;
      // Wrap the authenticated RemoteConnection in the L1 LAN-WS adapter; the
      // bridge depends on the transport interface (L2 RPC + L1 pane bytes), not
      // on RemoteConnection directly (handoff plan §5.3, D6/D7).
      bridge.attach(createLanWsTransport(conn));
      // DataProvider consumers (FS/git/search) ride the same shimmed invoke.
      setTransport(new TauriDataProvider());
      try {
        // WebSocket `connected` only proves the upgrade/auth boundary. Verify
        // the first workspace snapshot before releasing the page gate, otherwise
        // +page can race bridge `$/hello` and render an empty shell.
        const workspaces = await bridge.invoke<Array<{ id?: string }>>(
          'list_workspaces',
          {},
          { timeoutMs: WEB_REMOTE_READY_TIMEOUT_MS },
        );
        if (attempt !== connectAttempt) return;
        const activeWorkspaceId = await bridge.invoke<string>(
          'get_active_workspace_id',
          {},
          { timeoutMs: WEB_REMOTE_READY_TIMEOUT_MS },
        );
        if (attempt !== connectAttempt) return;
        const workspaceId = activeWorkspaceId || workspaces.find((workspace) => workspace.id)?.id;
        if (!workspaceId) throw new Error('remote host returned no workspace');
        await bridge.invoke(
          'get_pane_layout_for',
          { workspaceId },
          { timeoutMs: WEB_REMOTE_READY_TIMEOUT_MS },
        );
        if (attempt !== connectAttempt) return;
        ready = true;
      } catch {
        if (attempt !== connectAttempt) return;
        bridge.detach();
        conn.disconnect();
        loading = false;
        phase = 'error';
        errorMsg = tr('main.remoteGateErrReconnect');
      }
    };

    let stopConnectListener = () => {};
    const connectWith = (token: string) => {
      stopConnectListener();
      const attempt = ++connectAttempt;
      loading = true;
      errorMsg = '';
      phase = 'connecting';
      retryConnection = () => connectWith(token);
      const unsub = conn.onStateChange((s) => {
        if (s === 'connected') {
          if (attempt !== connectAttempt) return;
          loading = false;
          unsub();
          void finish(attempt);
        } else if (s === 'error') {
          if (attempt !== connectAttempt) return;
          const failure = conn.lastFailure();
          const cat = failure?.category;
          loading = false;
          if (cat === 'user') {
            unsub();
            conn.disconnect();
            clearRemoteToken();
            phase = 'need-code';
          } else {
            // Socket retries and foreground recovery belong to the transport.
            phase = 'error';
          }
          errorMsg = tr('main.remoteGateErrReconnect');
        }
      });
      stopConnectListener = unsub;
      conn.connect(host, port, token, 'token');
    };

    // Try saved token first; fall back to the 6-digit TOTP prompt.
    const saved = readRemoteToken();
    if (saved) {
      connectWith(saved);
    } else {
      phase = 'need-code';
    }

    // Expose the submit handler to the template via closure.
    submitCode = () => {
      const numeric = code.replace(/\D/g, '').slice(0, 6);
      if (numeric.length < 6 || loading) return;
      code = '';
      loading = true;
      errorMsg = '';
      showCertHint = false;
      fetch('/verify', {
        method: 'POST',
        headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
        // §L-3: the token and WebSocket must use the same device binding.
        body: `code=${encodeURIComponent(numeric)}&device=${encodeURIComponent(getRemoteDeviceId())}`,
      })
        .then((r) => r.json())
        .then((d) => {
          if (d.success && d.token) {
            writeRemoteToken(d.token);
            connectWith(d.token);
          } else {
            loading = false;
            errorMsg = d.message || tr('main.remoteGateErrInvalidCode');
          }
        })
        .catch(() => {
          loading = false;
          // JOB1 root cause: `fetch('/verify')` is SAME-ORIGIN against the remote
          // server (this bundle is only ever served by server.rs over its own
          // HTTPS origin, never by Vite). An opaque rejection here on an https
          // page is therefore almost always the self-signed cert being
          // untrusted (ERR_CERT_*) — not a true network outage. Surface the
          // cert-trust hint + CA download instead of a confusing "网络错误".
          if (location.protocol === 'https:') {
            showCertHint = true;
            errorMsg = tr('main.remoteGateErrCert');
          } else {
            errorMsg = tr('main.remoteGateErrNetwork');
          }
        });
    };
  }

  let submitCode = () => {};
  let retryConnection = () => {};

  // §4 云端 TOTP：boot 句柄（连上后用于经 CONTROL 通道发码验证）。
  let cloudHandle = $state<import('$lib/remote/cloud/cloudControllerBoot').CloudControllerHandle | null>(null);

  // §4 controller 端 TOTP 提交：把 6 位 code 经 CONTROL 通道发给 host 验证；
  // ok → 标记 ready（放行桌面 UI）；fail/超时 → 错误提示 + 允许重试。
  // §v0.1.91：成功路径不再写 sessionStorage —— 信任授权是主恢复路径，TOTP 仅
  // 用于首次认证或 grant 失效后的重新认证；缓存 6 位 code 等于把 RFC 6238 30s
  // 寿命延长到跨刷新，破坏 zero-trust 边界。grant 重新建立后会回到 trust-grant
  // 静默握手，无需此缓存。
  function submitTotp() {
    const numeric = code.replace(/\D/g, '').slice(0, 6);
    if (numeric.length < 6 || loading || !cloudHandle) return;
    loading = true;
    errorMsg = '';
    cloudHandle
      .verifyTotp(numeric)
      .then((ok) => {
        loading = false;
        if (ok) {
          code = '';
          ready = true;
        } else {
          code = '';
          errorMsg = tr('main.totpGateErrInvalid');
        }
      })
      .catch(() => {
        loading = false;
        code = '';
        errorMsg = tr('main.totpGateErrNetwork');
      });
  }

  // §A.7 (2026-05-08): the @fontsource/noto-color-emoji webfont was
  // removed — WebView2 / Chromium versions in the Tauri runtime fail
  // to render Noto's COLRv1 outlines via canvas `fillText`. Removing
  // the bundled webfont lets the font-family stack fall through cleanly
  // to the system emoji fonts, which are reliable across all platforms.
</script>

<QueryClientProvider client={queryClient}>
{#if bareMode && cloudHandle}
  {#if BareTerminalComp}
    <BareTerminalComp handle={cloudHandle} connState={bareState} transport={bareTransport} error={errorMsg} />
  {:else}
    <div class="wr-gate"><p class="wr-sub">{$t('main.remoteGateConnecting')}</p></div>
  {/if}
{:else if ready}
  <div class="min-h-screen min-h-[100dvh] bg-[var(--rg-bg)] text-[var(--rg-fg)] antialiased">
    {#if editorWindow}
      {#if EditorWindowComp}
        <EditorWindowComp />
      {:else}
        <div class="flex items-center justify-center min-h-[100dvh] text-[var(--rg-fg-muted)]">加载编辑器…</div>
      {/if}
    {:else}
      {@render children()}
    {/if}
  </div>
{:else}
  <div class="wr-gate">
    {#if phase === 'need-code'}
      <h1>Ridge Remote</h1>
      <p class="wr-sub">{$t('main.remoteGateSubtitle')}</p>
      <div class="wr-card">
        <input
          type="text" inputmode="numeric" maxlength={6}
          placeholder={$t('main.remoteGatePlaceholder')}
          value={code}
          oninput={(e) => { code = e.currentTarget.value.replace(/\D/g, '').slice(0, 6); errorMsg = ''; }}
          onkeydown={(e) => { if (e.key === 'Enter') submitCode(); }}
        />
        {#if errorMsg}<p class="wr-error">{errorMsg}</p>{/if}
        <!-- JOB1: cert-trust escape hatch — `/ridge-ca.crt` is the public CA
             served by server.rs (no token). Trusting it once silences the
             self-signed warning that was blocking the same-origin verify fetch. -->
        {#if showCertHint}
          <a class="wr-trust" href="/ridge-ca.crt" download="ridge-remote-ca.crt">
            {$t('main.remoteGateTrustCert')}
          </a>
        {/if}
        <button onclick={() => submitCode()} disabled={code.length < 6 || loading}>
          {loading ? $t('main.remoteGateVerifying') : $t('main.remoteGateConnect')}
        </button>
      </div>
    {:else if phase === 'need-totp'}
      <!-- §4 云端 TOTP 二次验证：连上后输入 host（桌面端 Cloud tab）展示的 6 位 code。 -->
      <h1>Ridge Remote</h1>
      <p class="wr-sub">{$t('main.totpGateSubtitle')}</p>
      <div class="wr-card">
        <input
          type="text" inputmode="numeric" maxlength={6}
          placeholder={$t('main.remoteGatePlaceholder')}
          value={code}
          oninput={(e) => { code = e.currentTarget.value.replace(/\D/g, '').slice(0, 6); errorMsg = ''; }}
          onkeydown={(e) => { if (e.key === 'Enter') submitTotp(); }}
        />
        {#if errorMsg}<p class="wr-error">{errorMsg}</p>{/if}
        <button onclick={() => submitTotp()} disabled={code.length < 6 || loading}>
          {loading ? $t('main.remoteGateVerifying') : $t('main.totpGateVerify')}
        </button>
      </div>
    {:else}
      <p class="wr-sub">{$t('main.remoteGateConnecting')}</p>
      {#if errorMsg}<p class="wr-error">{errorMsg}</p>{/if}
      {#if phase === 'error'}<button onclick={() => retryConnection()}>{$t('main.remoteGateConnect')}</button>{/if}
    {/if}
  </div>
{/if}

{#if dev && browser && !WEB_REMOTE}
  <DevIssueDialog />
{/if}

<!-- Domain Zero / D2：HITL 人类中间审批模态（全局高优先级覆盖层）。无待审批时不渲染。 -->
{#if ready && browser && !WEB_REMOTE && !editorWindow}
  <HitlApprovalModal />
{/if}
</QueryClientProvider>

<style>
  .wr-gate { position: fixed; inset: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; padding: 24px; background: var(--rg-bg, #0d1117); color: var(--rg-fg, #e6edf3); }
  .wr-gate h1 { font-size: 20px; font-weight: 600; margin-bottom: 4px; }
  .wr-sub { color: var(--rg-fg-muted, #8b949e); font-size: 14px; margin-bottom: 24px; text-align: center; }
  .wr-card { width: 100%; max-width: 340px; background: var(--rg-surface, #161b22); border: 1px solid var(--rg-border-bright, #30363d); border-radius: 12px; padding: 24px; text-align: center; }
  .wr-card input { width: 100%; height: 48px; padding: 0 16px; border: 2px solid var(--rg-border-bright, #30363d); border-radius: 10px; background: var(--rg-bg, #0d1117); color: var(--rg-fg, #e6edf3); font-size: 24px; font-weight: 700; letter-spacing: 8px; text-align: center; outline: none; }
  .wr-card input:focus { border-color: var(--rg-accent, #7fb069); }
  .wr-error { color: var(--rg-ansi-red, #f85149); font-size: 13px; margin-top: 8px; }
  .wr-trust { display: inline-block; margin-top: 12px; font-size: 13px; color: var(--rg-accent, #7fb069); text-decoration: underline; cursor: pointer; }
  .wr-card button { width: 100%; height: 48px; border: none; border-radius: 10px; font-size: 16px; font-weight: 600; cursor: pointer; margin-top: 16px; background: var(--rg-ansi-green, #2ea043); color: #fff; }
  .wr-card button:disabled { opacity: .4; cursor: not-allowed; }
</style>
