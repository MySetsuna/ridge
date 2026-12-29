import { describe, expect, it } from 'vitest';
import {
  AnsiTextBuffer,
  encodeFallbackKey,
  gpuTerminalUsable,
} from './bareTerminalFallback';

const enc = new TextEncoder();
const dec = new TextDecoder();

describe('gpuTerminalUsable', () => {
  it('WebGPU adapter 可用即可', () => {
    expect(gpuTerminalUsable({ webgpuAdapter: true, webgl2: false })).toBe(true);
  });
  it('WebGL2 可用即可', () => {
    expect(gpuTerminalUsable({ webgpuAdapter: false, webgl2: true })).toBe(true);
  });
  it('两者都不可用 → 降级文本终端', () => {
    expect(gpuTerminalUsable({ webgpuAdapter: false, webgl2: false })).toBe(false);
  });
});

describe('AnsiTextBuffer', () => {
  it('剥离 SGR 颜色并保留文本与换行', () => {
    const buf = new AnsiTextBuffer();
    buf.feed(enc.encode('\x1b[32mhello\x1b[0m\r\nworld\r\n'));
    expect(buf.toString()).toBe('hello\nworld\n');
  });

  it('echo 输出可见：prompt + 命令 + 结果', () => {
    const buf = new AnsiTextBuffer();
    buf.feed(enc.encode('PS C:\\> echo RIDGE_REMOTE_OK\r\nRIDGE_REMOTE_OK\r\nPS C:\\> '));
    expect(buf.toString()).toContain('RIDGE_REMOTE_OK');
    expect(buf.toString().split('\n')).toHaveLength(3);
  });

  it('OSC 标题序列被吞掉', () => {
    const buf = new AnsiTextBuffer();
    buf.feed(enc.encode('\x1b]0;pwsh\x07ready'));
    expect(buf.toString()).toBe('ready');
  });

  it('跨帧截断的转义序列拼接解析', () => {
    const buf = new AnsiTextBuffer();
    buf.feed(enc.encode('a\x1b[3'));
    buf.feed(enc.encode('1mred\x1b[0m'));
    expect(buf.toString()).toBe('ared');
  });

  it('CR 覆盖本行（进度重绘）', () => {
    const buf = new AnsiTextBuffer();
    buf.feed(enc.encode('50%\r100%\r\ndone'));
    expect(buf.toString()).toBe('100%\ndone');
  });

  it('退格删除上一字符', () => {
    const buf = new AnsiTextBuffer();
    buf.feed(enc.encode('echx\b o'));
    expect(buf.toString()).toBe('ech o');
  });

  it('清屏序列清空缓冲', () => {
    const buf = new AnsiTextBuffer();
    buf.feed(enc.encode('old\n\x1b[2J\x1b[Hnew'));
    expect(buf.toString()).toBe('new');
  });

  it('行数有界', () => {
    const buf = new AnsiTextBuffer(3);
    buf.feed(enc.encode('1\n2\n3\n4\n5'));
    expect(buf.toString()).toBe('3\n4\n5');
  });

  it('UTF-8 多字节跨帧不乱码', () => {
    const buf = new AnsiTextBuffer();
    const bytes = enc.encode('中文输出');
    buf.feed(bytes.slice(0, 4));
    buf.feed(bytes.slice(4));
    expect(buf.toString()).toBe('中文输出');
  });
});

describe('encodeFallbackKey', () => {
  it('Enter/Backspace/方向键', () => {
    expect(dec.decode(encodeFallbackKey({ key: 'Enter' })!)).toBe('\r');
    expect(dec.decode(encodeFallbackKey({ key: 'Backspace' })!)).toBe('\x7f');
    expect(dec.decode(encodeFallbackKey({ key: 'ArrowUp' })!)).toBe('\x1b[A');
  });
  it('普通字符与 Ctrl+C', () => {
    expect(dec.decode(encodeFallbackKey({ key: 'a' })!)).toBe('a');
    expect(encodeFallbackKey({ key: 'c', ctrlKey: true })).toEqual(new Uint8Array([3]));
  });
  it('meta 组合放行浏览器', () => {
    expect(encodeFallbackKey({ key: 'r', metaKey: true })).toBeNull();
    expect(encodeFallbackKey({ key: 'F5' })).toBeNull();
  });
});
