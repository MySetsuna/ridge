// DOM 文本终端兜底（terminal-bare）：WebGPU 与 WebGL2 都不可用（或 GPU
// attach 初始化失败）时，BareTerminal 降级到本模块的纯文本渲染——剥离
// ANSI 转义后按行呈现裸字节流，键盘输入编码回 PTY 字节。GPU 路径
// （TerminalCanvas/TerminalManager）仍是首选，本模块只保证受限环境
// （云端浏览器/无 GPU 沙箱）下终端可读可输入，不黑屏。

export interface GpuSupportProbe {
  /** navigator.gpu 存在且 requestAdapter() 返回非空 adapter。 */
  webgpuAdapter: boolean;
  /** canvas.getContext('webgl2') 成功。 */
  webgl2: boolean;
}

/** GPU 终端可用 = WebGPU adapter 或 WebGL2 任一可用（manager 两路都支持）。 */
export function gpuTerminalUsable(probe: GpuSupportProbe): boolean {
  return probe.webgpuAdapter || probe.webgl2;
}

/**
 * 浏览器侧 GPU 能力预检。任一探测抛错都按不可用处理，绝不向上抛——
 * 预检失败的后果只能是降级文本终端，不能是黑屏。
 */
export async function probeGpuTerminalSupport(): Promise<GpuSupportProbe> {
  let webgpuAdapter = false;
  try {
    const gpu = (globalThis.navigator as Navigator & {
      gpu?: { requestAdapter(): Promise<unknown> };
    } | undefined)?.gpu;
    if (gpu) webgpuAdapter = (await gpu.requestAdapter()) != null;
  } catch {
    webgpuAdapter = false;
  }
  let webgl2 = false;
  try {
    const canvas = document.createElement('canvas');
    webgl2 = canvas.getContext('webgl2') != null;
  } catch {
    webgl2 = false;
  }
  return { webgpuAdapter, webgl2 };
}

const ESC = '\x1b';
const BEL = '\x07';

/**
 * 有界纯文本终端缓冲：吃裸字节（UTF-8 流式解码），剥离 CSI/OSC/单字符
 * 转义，处理 CR/LF/BS/TAB，保留最近 maxLines 行。刻意不做光标寻址/
 * alt-screen 仿真——兜底目标是 shell 输出可读（echo/prompt/命令结果），
 * 全屏 TUI 在文本模式下只保证不崩、不乱码刷屏。
 */
export class AnsiTextBuffer {
  private lines: string[] = [''];
  private decoder = new TextDecoder('utf-8', { fatal: false });
  /** 跨帧未闭合的转义序列尾巴，下一帧拼接后继续解析。 */
  private pendingEscape = '';

  constructor(private readonly maxLines = 2000) {}

  feed(bytes: Uint8Array): void {
    this.feedText(this.decoder.decode(bytes, { stream: true }));
  }

  feedText(raw: string): void {
    const text = this.pendingEscape + raw;
    this.pendingEscape = '';
    let i = 0;
    while (i < text.length) {
      const ch = text[i];
      if (ch === ESC) {
        const consumed = this.consumeEscape(text, i);
        if (consumed === -1) {
          // 转义序列未闭合（帧边界截断）：留到下一帧。
          this.pendingEscape = text.slice(i);
          return;
        }
        i += consumed;
        continue;
      }
      if (ch === '\n') {
        this.lines.push('');
        this.trim();
      } else if (ch === '\r') {
        // CR 回到行首：后续字符覆盖本行（进度条/prompt 重绘的常见形态）。
        // 若紧跟 LF 由 LF 换行，这里先清空本行等覆盖写入。
        if (text[i + 1] !== '\n') this.lines[this.lines.length - 1] = '';
      } else if (ch === '\b' || ch === '\x7f') {
        const last = this.lines[this.lines.length - 1];
        this.lines[this.lines.length - 1] = last.slice(0, -1);
      } else if (ch === '\t') {
        this.append('    ');
      } else if (ch >= ' ' || ch === '\u00a0') {
        this.append(ch);
      }
      // 其余 C0 控制字符直接丢弃。
      i += 1;
    }
  }

  /** 返回消费的字符数；-1 表示序列未闭合需等下一帧。 */
  private consumeEscape(text: string, start: number): number {
    const next = text[start + 1];
    if (next === undefined) return -1;
    if (next === '[') {
      // CSI：ESC [ 参数字节(0x30-0x3F) 中间字节(0x20-0x2F) 终结字节(0x40-0x7E)
      let j = start + 2;
      while (j < text.length && text[j] >= '0' && text[j] <= '?') j += 1;
      while (j < text.length && text[j] >= ' ' && text[j] <= '/') j += 1;
      if (j >= text.length) return -1;
      const final = text[j];
      // ED(擦除显示) 2/3 与 EL(擦除行) 2：清屏/清行语义保留，其余忽略。
      const params = text.slice(start + 2, j);
      if (final === 'J' && (params === '2' || params === '3')) {
        this.lines = [''];
      } else if (final === 'K' && params === '2') {
        this.lines[this.lines.length - 1] = '';
      }
      return j - start + 1;
    }
    if (next === ']') {
      // OSC：ESC ] ... BEL 或 ESC \ 终结。
      let j = start + 2;
      while (j < text.length) {
        if (text[j] === BEL) return j - start + 1;
        if (text[j] === ESC && text[j + 1] === '\\') return j - start + 2;
        j += 1;
      }
      return -1;
    }
    // 其余 ESC + 单字符（字符集切换等）：连同可能的中间字节一并吞掉。
    let j = start + 1;
    while (j < text.length && text[j] >= ' ' && text[j] <= '/') j += 1;
    if (j >= text.length) return -1;
    return j - start + 1;
  }

  private append(s: string): void {
    this.lines[this.lines.length - 1] += s;
  }

  private trim(): void {
    if (this.lines.length > this.maxLines) {
      this.lines.splice(0, this.lines.length - this.maxLines);
    }
  }

  toString(): string {
    return this.lines.join('\n');
  }
}

export interface FallbackKeyEvent {
  key: string;
  ctrlKey?: boolean;
  altKey?: boolean;
  metaKey?: boolean;
  shiftKey?: boolean;
}

const encoder = new TextEncoder();

/**
 * 兜底模式键盘编码：KeyboardEvent 形态 → PTY 字节。返回 null 表示不处理
 * （交给浏览器，如刷新/复制快捷键）。metaKey 组合一律放行，避免劫持系统键。
 */
export function encodeFallbackKey(e: FallbackKeyEvent): Uint8Array | null {
  if (e.metaKey) return null;
  const ctrl = !!e.ctrlKey;
  const alt = !!e.altKey;
  switch (e.key) {
    case 'Enter': return encoder.encode('\r');
    case 'Backspace': return encoder.encode('\x7f');
    case 'Tab': return encoder.encode(e.shiftKey ? '\x1b[Z' : '\t');
    case 'Escape': return encoder.encode(ESC);
    case 'ArrowUp': return encoder.encode('\x1b[A');
    case 'ArrowDown': return encoder.encode('\x1b[B');
    case 'ArrowRight': return encoder.encode('\x1b[C');
    case 'ArrowLeft': return encoder.encode('\x1b[D');
    case 'Home': return encoder.encode('\x1b[H');
    case 'End': return encoder.encode('\x1b[F');
    case 'PageUp': return encoder.encode('\x1b[5~');
    case 'PageDown': return encoder.encode('\x1b[6~');
    case 'Delete': return encoder.encode('\x1b[3~');
    case 'Insert': return encoder.encode('\x1b[2~');
    default: break;
  }
  if (e.key.length !== 1) return null;
  if (ctrl && !alt) {
    const code = e.key.toUpperCase().charCodeAt(0);
    // Ctrl+A..Z → 0x01..0x1A；Ctrl+[ \ ] ^ _ 同理；其余组合放行浏览器。
    if (code >= 0x40 && code <= 0x5f) return new Uint8Array([code - 0x40]);
    if (e.key === ' ') return new Uint8Array([0]);
    return null;
  }
  if (alt && !ctrl) return encoder.encode(ESC + e.key);
  if (ctrl && alt) return null;
  return encoder.encode(e.key);
}
