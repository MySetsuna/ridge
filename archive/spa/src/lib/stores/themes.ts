import { writable, get } from 'svelte/store';
import { invoke, convertFileSrc } from '@tauri-apps/api/core';
import { trimTrailingSeparators } from '$lib/utils/path';

// Splash loader contract. `primary` / `secondary` are required and feed
// the SVG stroke and accent fill. Everything else is optional — fields
// missing from a theme fall back to the hardcoded defaults baked into
// `archive/spa/src/app.html`'s CSS variables (no per-theme value = current visual).
//
// Numbers are interpreted as: pixel lengths for *Width / *Radius,
// milliseconds for *DurationMs / *DelayMs, raw scalars for opacities and
// the breathe-scale knob.
export interface LoaderConfig {
  primary: string;
  secondary: string;
  bg?: string;
  accentGlow?: string;
  strokeWidth?: number;
  cornerRadius?: number;
  drawDurationMs?: number;
  breatheDurationMs?: number;
  crossDelayMs?: number;
  fadeOutDurationMs?: number;
  fillOpacityPrimary?: number;
  fillOpacitySecondary?: number;
}

export interface ThemeEntry {
  id: string;
  label: string;
  type: 'dark' | 'light';
  loader: LoaderConfig;
  colors: Record<string, string>;
  bgImage?: string;        // theme-assets/ 下的文件名
  bgImageOpacity?: number; // 0..1，缺省视为 1
}

export interface ThemeFile {
  version: number;
  themes: ThemeEntry[];
}

const store = writable<ThemeFile>({ version: 1, themes: [] });

export const themeData = { subscribe: store.subscribe };

export function getThemeIds(): string[] {
  return get(store).themes.map(t => t.id);
}

export function getThemeLabels(): Record<string, string> {
  const out: Record<string, string> = {};
  for (const t of get(store).themes) {
    out[t.id] = t.label;
  }
  return out;
}

export function getTheme(id: string): ThemeEntry | undefined {
  return get(store).themes.find(t => t.id === id);
}

let _resolved = false;

export async function initThemeSystem(): Promise<void> {
  if (_resolved) return;
  try {
    const tf = await invoke<ThemeFile>('get_theme_data');
    // 兜底：host（特别是 desktop-kernel 子集）返回 null 或缺 themes 字段时，
    // 强制写入带空 themes 的合法 ThemeFile，避免后续 $themeData.themes 报
    // "Cannot read properties of null (reading 'themes')" 把整条 boot IIFE
    // 拖垮（参见 +page.svelte startWebRemoteBoot 注释）。
    const safe: ThemeFile =
      tf && Array.isArray(tf.themes)
        ? tf
        : { version: tf?.version ?? 1, themes: [] };
    store.set(safe);
    _resolved = true;
  } catch (e) {
    // reduced-capability host（无头 cli host / 精简 cloud host）不实现 get_theme_data。
    // 历史上这里 re-throw，会令 +page.svelte 启动 IIFE 在第一行整体中断 —— 后续
    // refreshWorkspaces / ensureActiveWorkspace 全被跳过，控制端永远停在「请先选择一个
    // 工作区」、终端不渲染。改为降级：保留默认（空）主题集继续启动，applyTheme 对未知
    // 主题 no-op、终端回退 CSS 默认色。不置 _resolved —— 留待将来连到支持主题的 host 重试。
    console.warn('initThemeSystem: get_theme_data 不可用（reduced-capability host），降级默认主题继续启动', e);
  }
}

/** 自定义主题 id 前缀（与 ridge-core CUSTOM_ID_PREFIX 对齐）。 */
export const CUSTOM_ID_PREFIX = 'custom-';

/** 是否自定义主题（可编辑/删除）。 */
export function isCustomTheme(id: string): boolean {
  return id.startsWith(CUSTOM_ID_PREFIX);
}

/** 由 label 生成 `custom-` 前缀 id（与后端规则一致，前端仅用于预测；最终以后端返回为准）。 */
export function slugifyThemeId(label: string): string {
  let slug = '';
  let prevDash = false;
  for (const ch of label.trim()) {
    if (/\p{L}|\p{N}/u.test(ch)) {
      slug += ch.toLowerCase();
      prevDash = false;
    } else if (!prevDash) {
      slug += '-';
      prevDash = true;
    }
  }
  let start = 0;
  while (start < slug.length && slug[start] === '-') start += 1;
  let end = slug.length;
  while (end > start && slug[end - 1] === '-') end -= 1;
  slug = slug.slice(start, end);
  return CUSTOM_ID_PREFIX + (slug || 'theme');
}

/** 重新从后端拉取合并后的主题目录（含用户主题）。 */
export async function refreshThemes(): Promise<void> {
  try {
    const tf = await invoke<ThemeFile>('get_theme_data');
    store.set(tf);
  } catch (e) {
    console.warn('refreshThemes failed', e);
  }
}

/** 保存（新增/编辑）自定义主题，返回后端规整后的 entry，并刷新 store。 */
export async function saveCustomTheme(entry: ThemeEntry): Promise<ThemeEntry> {
  const saved = await invoke<ThemeEntry>('save_user_theme', { entry });
  await refreshThemes();
  return saved;
}

/** 删除自定义主题并刷新 store。 */
export async function deleteCustomTheme(id: string): Promise<void> {
  await invoke('delete_user_theme', { id });
  await refreshThemes();
}

/** 把图片字节存到 theme-assets/，返回文件名。 */
export async function saveThemeBgImage(bytes: Uint8Array, ext: string): Promise<string> {
  return invoke<string>('save_theme_bg_image', { bytes: Array.from(bytes), ext });
}

/** 让后端从磁盘路径读取并存图（前端无 fs 插件时用），返回文件名。 */
export async function saveThemeBgImageFromPath(path: string): Promise<string> {
  return invoke<string>('save_theme_bg_image_from_path', { path });
}

// ── 活动主题背景图信号 ──────────────────────────────────────────────
export interface ActiveBgImage {
  url: string | null;     // convertFileSrc 后的可加载 URL
  opacity: number;        // 0..1
}
const bgImageStore = writable<ActiveBgImage>({ url: null, opacity: 1 });
export const activeBgImage = { subscribe: bgImageStore.subscribe };

// ── GPU 壁纸 RGBA 信号（WebGPU 渲染路径专用）────────────────────────
export interface ActiveWallpaperGpu {
  rgba: Uint8Array;
  width: number;
  height: number;
  opacity: number;
}
const wallpaperGpuStore = writable<ActiveWallpaperGpu | null>(null);
export const activeWallpaperGpu: { subscribe: typeof wallpaperGpuStore.subscribe } = {
  subscribe: wallpaperGpuStore.subscribe,
};

// 三态：undefined = 未尝试，null = 已失败（永久跳过），string = 已缓存
let _assetsDir: string | null | undefined = undefined;
async function assetsDir(): Promise<string | null> {
  if (_assetsDir !== undefined) return _assetsDir;   // null 也命中，直接返回
  try {
    _assetsDir = await invoke<string>('get_theme_assets_dir');
  } catch {
    _assetsDir = null;   // 失败后永远跳过 invoke
  }
  return _assetsDir;
}

/**
 * 把一个主题的 `bgImage` 文件名解析成可加载 URL（拼 theme-assets 目录 + convertFileSrc）。
 * 无背景图、或宿主无 theme-assets 目录（精简/远控 host）时返回 null。
 * 共享给 activeBgImage 信号、设置面板卡片预览、编辑器预览，避免重复拼目录逻辑。
 */
export async function resolveThemeBgUrl(t: ThemeEntry | undefined): Promise<string | null> {
  if (!t?.bgImage) return null;
  const dir = await assetsDir();
  if (!dir) return null;
  const cleanDir = trimTrailingSeparators(dir);
  const sep = cleanDir.includes('\\') ? '\\' : '/';
  return convertFileSrc(`${cleanDir}${sep}${t.bgImage}`);
}

/**
 * 把一个主题的背景图解码为 RGBA 像素数组（用于 WebGPU 上传）。
 * 无背景图 / 解码失败时返回 null（调用方降级纯色）。
 */
const _inflightBgDecodes = new Map<string, Promise<ActiveWallpaperGpu | null>>();

// Bound user-provided wallpaper decode/upload. Native-size camera images can
// briefly duplicate tens or hundreds of MB in WebView2 during getImageData().
export const WALLPAPER_MAX_EDGE = 4096;
export const WALLPAPER_MAX_PIXELS = 16_000_000;

export function constrainWallpaperSize(width: number, height: number): { width: number; height: number } {
  if (!Number.isFinite(width) || !Number.isFinite(height) || width <= 0 || height <= 0) {
    return { width: 0, height: 0 };
  }
  const scale = Math.min(
    1,
    WALLPAPER_MAX_EDGE / width,
    WALLPAPER_MAX_EDGE / height,
    Math.sqrt(WALLPAPER_MAX_PIXELS / (width * height)),
  );
  return {
    width: Math.max(1, Math.floor(width * scale)),
    height: Math.max(1, Math.floor(height * scale)),
  };
}

function deferWallpaperDecode(): Promise<void> {
  if (typeof window === 'undefined') return Promise.resolve();
  const idleWindow = window as Window & {
    requestIdleCallback?: (callback: () => void, options?: { timeout?: number }) => number;
  };
  return new Promise((resolve) => {
    if (idleWindow.requestIdleCallback) {
      idleWindow.requestIdleCallback(() => resolve(), { timeout: 1000 });
    } else {
      globalThis.setTimeout(resolve, 0);
    }
  });
}

async function decodeThemeBgRgba(
  t: ThemeEntry | undefined,
  resolvedUrl?: string | null,
): Promise<ActiveWallpaperGpu | null> {
  if (!t?.bgImage) return null;
  const url = resolvedUrl ?? await resolveThemeBgUrl(t);
  if (!url) return null;

  // Theme toggles can arrive faster than an image decode. Share one decode
  // per URL so a rapid switch cannot queue duplicate Image + Canvas2D work.
  const existing = _inflightBgDecodes.get(url);
  if (existing !== undefined) return existing;

  const pending = decodeThemeBgRgbaImpl(t, url);
  _inflightBgDecodes.set(url, pending);
  void pending.finally(() => {
    if (_inflightBgDecodes.get(url) === pending) _inflightBgDecodes.delete(url);
  });
  return pending;
}

async function decodeThemeBgRgbaImpl(
  t: ThemeEntry,
  url: string,
): Promise<ActiveWallpaperGpu | null> {
  try {
    // §wallpaper-fix: 用 <img> 元素加载（走 CSP img-src——asset.localhost 在白名单，
    // 旧 .rg-pane-bgimg 的 CSS background-image 即如此），而非 fetch（走 connect-src，
    // asset.localhost 不在白名单 → "Failed to fetch" 被 CSP 拦）。crossOrigin='anonymous'
    // 让 Tauri asset 协议（返回 ACAO:*）下 drawImage 不污染 canvas，getImageData 可读。
    // 已 CDP 实测：带 crossOrigin 可读像素；不带则 canvas tainted → SecurityError。
    const img = await new Promise<HTMLImageElement>((resolve, reject) => {
      const im = new Image();
      im.crossOrigin = 'anonymous';
      im.onload = () => resolve(im);
      im.onerror = () => reject(new Error(`image load failed: ${url}`));
      im.src = url;
    });
    const width = img.naturalWidth;
    const height = img.naturalHeight;
    if (!width || !height) return null;
    const { width: targetWidth, height: targetHeight } = constrainWallpaperSize(width, height);
    const canvas = document.createElement('canvas');
    canvas.width = targetWidth;
    canvas.height = targetHeight;
    const ctx2d = canvas.getContext('2d', { willReadFrequently: true });
    if (!ctx2d) return null;
    ctx2d.drawImage(img, 0, 0, targetWidth, targetHeight);
    const imageData = ctx2d.getImageData(0, 0, targetWidth, targetHeight);
    return {
      rgba: new Uint8Array(imageData.data.buffer),
      width: targetWidth,
      height: targetHeight,
      opacity: t.bgImageOpacity ?? 1,
    };
  } catch (e) {
    console.warn('decodeThemeBgRgba: 解码失败，降级纯色', e);
    return null;
  }
}

/** 解析某主题的背景图为可加载 URL，更新 activeBgImage 信号。fire-and-forget。 */
let _bgGeneration = 0;
export async function setActiveBgImage(themeId: string): Promise<void> {
  const generation = ++_bgGeneration;
  const t = getTheme(themeId);
  const opacity = t?.bgImageOpacity ?? 1;
  const url = await resolveThemeBgUrl(t);
  // A newer theme wins. Do not let a slow image decode from an older click
  // overwrite the current wallpaper or keep repainting the host surface.
  if (generation !== _bgGeneration) return;
  bgImageStore.set({ url, opacity });
  // Let the first frame of a theme switch paint before image decode and
  // getImageData() consume the main thread. A newer theme still wins below.
  await deferWallpaperDecode();
  if (generation !== _bgGeneration) return;
  // GPU 路径：解码经 URL 去重，且只提交最新主题结果。
  const gpu = await decodeThemeBgRgba(t, url);
  if (generation !== _bgGeneration) return;
  wallpaperGpuStore.set(gpu);
}
