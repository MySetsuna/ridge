// vite.config.js
import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vite';
import path from 'path';
import { fileURLToPath } from 'url';
// @ts-ignore — @tailwindcss/vite v4 ships ESM-only with package `exports`
// that tsconfig `moduleResolution: "Node"` cannot resolve; resolved fine at
// runtime by vite's bundler-style resolver.
import tailwindcss from '@tailwindcss/vite';
import { syncGeneratedCsp } from './scripts/sync-generated-csp.mjs';
import { trustedMonacoStyles } from './scripts/monaco-trusted-styles.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));

// §web-remote: `RIDGE_WEB_REMOTE=1 vite build` produces a static SPA of the FULL
// desktop UI for serving to plain browsers by the LAN remote server. Every
// `@tauri-apps/api/*` import is redirected to the WS-backed shims in
// archive/spa/src/lib/transport/tauriShim so the desktop code runs untouched outside Tauri.
// Native desktop always uses shared Runtime business APIs and minimal OS adapters.
/** @param {string} f */
const shim = (f) => path.resolve(__dirname, 'archive/spa/src/lib/transport/tauriShim', f);

export default defineConfig(({ mode }) => {
  const WEB_REMOTE = !!process.env.RIDGE_WEB_REMOTE;
  const NATIVE_RUNTIME = !WEB_REMOTE && mode !== 'e2e';
  const BROWSER_E2E = mode === 'e2e';
  const TAURI_DEV_PORT = Number(process.env.RIDGE_DEV_SERVER_PORT || 5173);
  const TAURI_DEV_CDP = !!process.env.RIDGE_DEV_SERVER_PORT;
  /** @type {Record<string, string>} */
  const webRemoteAliases = {};
  if (WEB_REMOTE) {
    webRemoteAliases['@tauri-apps/api/core'] = shim('core.ts');
    webRemoteAliases['@tauri-apps/api/event'] = shim('event.ts');
    webRemoteAliases['@tauri-apps/api/window'] = shim('window.ts');
    webRemoteAliases['@tauri-apps/plugin-dialog'] = shim('dialog.ts');
    webRemoteAliases['@tauri-apps/plugin-clipboard-manager'] = shim('clipboard.ts');
    webRemoteAliases['@tauri-apps/plugin-opener'] = shim('opener.ts');
  }
  if (NATIVE_RUNTIME) {
    webRemoteAliases['@tauri-apps/api/core'] = path.resolve(__dirname, 'archive/spa/src/lib/transport/nativeRuntimeCore.ts');
    webRemoteAliases['@tauri-apps/api/event'] = path.resolve(__dirname, 'archive/spa/src/lib/transport/nativeRuntimeEvent.ts');
  }

  return {
  plugins: [
    trustedMonacoStyles(),
    sveltekit(),
    {
      name: 'ridge-generated-csp',
      configResolved(config) {
        // SvelteKit merges its own watch object after user config. Disable the
        // resolved watcher only for immutable browser smoke runs.
        if (BROWSER_E2E) config.server.watch = null;
      },
      transformIndexHtml: {
        order: 'post',
        handler(html) {
          return syncGeneratedCsp(html, { nativeRuntime: NATIVE_RUNTIME });
        },
      },
    },
    tailwindcss(), // 如果你使用了 Tailwind
  ],

  define: {
    // Build-time flag read by +layout.svelte and the shims. `false` in the
    // Tauri build lets the whole web-remote branch tree-shake away.
    'import.meta.env.RIDGE_WEB_REMOTE': JSON.stringify(WEB_REMOTE),
    'import.meta.env.RIDGE_NATIVE_RUNTIME': JSON.stringify(NATIVE_RUNTIME),
    'import.meta.env.RIDGE_E2E_BROWSER': JSON.stringify(BROWSER_E2E),
    // Build-time ridge-cloud base override (apiClient.ts BASE_DOMAIN). Empty in
    // normal builds → client falls back to the production base. The debug build
    // (scripts/tauri-build-debug.mjs) sets RIDGE_CLOUD_BASE_DOMAIN=localhost:5173
    // so the packaged app talks to a local ridge-cloud instance.
    'import.meta.env.RIDGE_CLOUD_BASE_DOMAIN': JSON.stringify(process.env.RIDGE_CLOUD_BASE_DOMAIN || ''),
    // Dev TLS 逃生开关：dev 默认全链路 TLS（apiClient cloudHttpScheme/cloudWsScheme）；
    // 置 RIDGE_CLOUD_DEV_PLAINTEXT=1 时回环 cloud 回退明文 http/ws（mkcert 故障调试）。
    'import.meta.env.RIDGE_CLOUD_DEV_PLAINTEXT': JSON.stringify(process.env.RIDGE_CLOUD_DEV_PLAINTEXT || ''),
  },

  resolve: {
    alias: webRemoteAliases,
  },

  // 路径别名在 svelte.config.js 的 kit.alias 中配置（与 SvelteKit / TS 一致）

  // Tauri dev 端口配置
  server: {
    // CDP mode supplies a dynamic loopback port. Keep the HTTP and HMR
    // listeners on that same IPv4 endpoint; `localhost` resolves to ::1 on
    // this host, where WebView2 dev startup can fail with EACCES.
    host: TAURI_DEV_CDP ? '127.0.0.1' : '0.0.0.0',
    port: TAURI_DEV_PORT,
    strictPort: TAURI_DEV_CDP,
    hmr: {
      // 浏览器侧 WebSocket 连接目标必须是可达地址。`0.0.0.0` 只能用于
      // 服务端 bind（监听全部接口），把它透传给 client 会被浏览器拒为
      // ERR_ADDRESS_INVALID，HMR 死循环重连。Tauri WebView 与本机浏览
      // 器都通过 localhost 访问 dev server，写死 localhost 即可。
      protocol: 'ws',
      host: TAURI_DEV_CDP ? '127.0.0.1' : 'localhost',
      port: TAURI_DEV_PORT,
    },
    // 允许 Tauri 的 WebView 访问
    fs: {
      allow: ['..'], // 允许访问 archive/src-tauri 等上级目录
    },
    // 排除构建产物、运行态及非前端文件，避免无关 churn 触发
    // Vite reload；Tauri/Cargo watcher 仍负责 Rust rebuild。
    // cargo dev 构建（build.rs）会重写 target/debug/remote-dist；vite
    // 监视这些产物时，Windows
    // ReadDirectoryChangesW 在目录被删除/重建瞬间会抛 UNKNOWN(errno -4094)，
    // 整个 dev server 崩溃退出。这些都是构建产物（已 gitignore），dev server
    // 无需监视。node_modules/.git 仍由 vite 默认忽略。
    watch: {
      ignored: [
        '**/target{,-*}/**',
        '**/{release,remote-dist,build,artifacts}/**',
        '**/.webview2-dev-cdp/**',
        '**/.iteration/**',
        '**/.codegraph/**',
        '**/*.rs',
        '**/Cargo.{toml,lock}',
        // 配置依赖共用此 watcher；保留该文件以触发 dev server restart。
        '**/scripts/!(sync-generated-csp.mjs){,/**}',
        '**/{docs,tests}/**',
        '**/{README,AGENTS,CLAUDE}.md',
        '**/*.{test,spec}.{js,mjs,cjs,ts,tsx,svelte}',
      ],
    },
  },

  // 构建配置
  build: {
    target: 'esnext',
    rollupOptions: {
      output: {
        manualChunks(id) {
          // §perf：不再用 manualChunks 强制 monaco / mermaid 单独成块。
          // 经实测，强制成块会让 rollup 把 Vite 的 `__vitePreload` helper（每个动态
          // import 都要用的 `W(async()=>…)`）co-locate 进这个大块；而根 layout /
          // app entry 为自身的动态 import 静态 `import{_}` 这个 helper → 把整块（4.2MB
          // monaco 或 2.7MB mermaid）拖成首屏 eager modulepreload（删 monaco 规则后
          // helper 只是"搬家"到 mermaid 块，故两者都得交还给 rollup）。二者现均为纯
          // 动态引用（monaco：FileEditor 懒挂载 + markdown.ts 懒 import；mermaid：
          // markdown.ts loadMermaid），交给 rollup 自动切 async chunk，helper 自然
          // 落到 eager 可达但不含这些大库的小共享块。
          // Split heavy desktop-only features from mobile build
          if (id.includes('node_modules/@tauri-apps/api')) {
            return 'tauri-api';
          }
          // NOTE: 不要按 `/lib/components/` 给 FileEditor/Monaco/DiffEditor 等做
          // 细粒度分组——那会制造循环 chunk（desktop-editor ↔ desktop-git）并把
          // FileEditor→monaco 拉进 SvelteKit `analyse` 加载的 server chunk 图，
          // 在 Node 里执行 monaco 顶层 `window` 引用 → `window is not defined`，
          // production build 崩。monaco/mermaid 仅经动态 import 引用，rollup 自然成块。
        },
      }
    },
    chunkSizeWarningLimit: 500,
  },

  // 优化依赖预构建
  optimizeDeps: {
    // SvelteKit has no root index.html for Vite's default dependency scan.
    // Discover the SPA (including lazy panels) before the first browser action.
    entries: BROWSER_E2E ? ['archive/spa/src/routes/+page.svelte', 'archive/spa/src/routes/+layout.svelte'] : undefined,
    include: [
      'monaco-editor',
      'svelte-splitpanes',
      '@tauri-apps/api',
      ...(BROWSER_E2E ? ['@tanstack/svelte-query'] : []),
      'qrcode',
    ],
    exclude: ['@ridge/term-wasm', '@ridge/term-font-wasm', '@ridge/term-render-wasm'],
  },
  ssr: {
    noExternal: ['qrcode'],
  },
  assetsInclude: ['**/*.wasm'],

  worker: {
    format: 'es',
  },
  };
});
