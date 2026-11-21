// archive/spa/src/lib/utils/path.ts
//
// 路径处理共用工具。原来散落在 MarkdownPreview.svelte 内（isExternalUrl /
// isWindowsAbsolute / joinPath / stripQuery / isCurrentDirHref），现在被
// linkResolver 与终端 detector 共用，提到这里。

/** True for schemes the OS shell should handle (browser / mail client). */
export function isExternalUrl(href: string): boolean {
  return /^(https?:|mailto:|ftp:|tel:)/i.test(href);
}

/** True for a Windows-style absolute path like `C:\...` or `C:/...`. */
export function isWindowsAbsolute(href: string): boolean {
  return /^[a-zA-Z]:[\\/]/.test(href);
}

/** True for a POSIX-style absolute path like `/foo/bar`. */
export function isPosixAbsolute(href: string): boolean {
  return href.startsWith('/');
}

/** True for `~` or `~/`. The actual `$HOME` substitution must happen
 *  upstream (前端无法可靠取系统 home，依赖后端命令展开)。 */
export function isHomeRelative(href: string): boolean {
  return href === '~' || href.startsWith('~/') || href.startsWith('~\\');
}

/** Remove trailing path separators without regex backtracking on user paths. */
export function trimTrailingSeparators(value: string): string {
  let end = value.length;
  while (end > 0 && (value[end - 1] === '/' || value[end - 1] === '\\')) end -= 1;
  return value.slice(0, end);
}

/**
 * Join `base` (a directory) with `rel` (a relative posix-style path). Keeps
 * the separator style of `base` when possible. Strips leading `./`.
 */
export function joinPath(base: string, rel: string): string {
  const sep = base.includes('\\') && !base.includes('/') ? '\\' : '/';
  const cleanBase = trimTrailingSeparators(base);
  const cleanRel = rel.replace(/^\.\//, '');
  // Normalise rel's own slashes to match base's sep
  const normalisedRel = cleanRel.split(/[\\/]+/).join(sep);
  return `${cleanBase}${sep}${normalisedRel}`;
}

/**
 * 把路径中的 `..` / `.` 段折叠掉。不会查 fs，仅做字符串归一。
 * 用于"是否属于某 cwd 树"的前缀比较。
 */
export function normalizePath(p: string): string {
  if (!p) return p;
  const winDrive = /^([a-zA-Z]):[\\/]/.test(p) ? p.slice(0, 3) : '';
  const rest = winDrive ? p.slice(3) : p;
  const sep = p.includes('\\') && !p.includes('/') ? '\\' : '/';
  const isAbs = winDrive || rest.startsWith('/') || rest.startsWith('\\');
  const stack = normalizeSegments(rest.split(/[\\/]+/).filter(Boolean), isAbs);
  const head = winDrive || (isAbs ? sep : '');
  return head + stack.join(sep);
}

type ComparablePath = {
	rootKey: string;
	rootDisplay: string;
	parts: string[];
	separator: '/' | '\\';
};

function comparablePath(raw: string): ComparablePath {
	const separator: '/' | '\\' = raw.includes('\\') && !raw.includes('/') ? '\\' : '/';
	const slashPath = raw.replaceAll('\\', '/');
	if (slashPath.startsWith('//')) {
		const segments = normalizeSegments(slashPath.slice(2).split('/').filter(Boolean), true);
		const authority = segments.slice(0, 2);
		const rootDisplay = authority.length > 0 ? `//${authority.join('/')}` : '//';
		return {
			rootKey: `unc:${rootDisplay.toLowerCase()}`,
			rootDisplay,
			parts: segments.slice(authority.length),
			separator,
		};
	}

	const normalized = normalizePath(raw).replaceAll('\\', '/');
	const drive = /^([A-Za-z]):(?:\/|$)/.exec(normalized);
	if (drive) {
		return {
			rootKey: `drive:${drive[1].toLowerCase()}`,
			rootDisplay: `${drive[1]}:/`,
			parts: normalized.slice(3).split('/').filter(Boolean),
			separator,
		};
	}

	if (normalized.startsWith('/')) {
		return { rootKey: 'posix:/', rootDisplay: '/', parts: normalized.slice(1).split('/').filter(Boolean), separator };
	}

	return { rootKey: 'relative:', rootDisplay: '', parts: normalized.split('/').filter(Boolean), separator };
}

/**
 * Return the lexical common directory of paths from one workspace.
 *
 * The frontend does not own a separate workspace-root fact; pane cwd is the
 * available projection. A common ancestor is deterministic across pane order,
 * while a first-entry choice changes when panes are split or restored.
 * Returns null when paths have different roots (for example, C: and D:).
 */
export function commonPathAncestor(paths: readonly string[]): string | null {
	const values = paths.map((path) => path.trim()).filter(Boolean);
	if (values.length === 0) return null;

	const first = comparablePath(values[0]);
	const commonLength = values.slice(1).reduce((length, value) => {
		if (length < 0) return length;
		const current = comparablePath(value);
		if (current.rootKey !== first.rootKey) return -1;
		const caseInsensitive = first.rootKey.startsWith('drive:') || first.rootKey.startsWith('unc:');
		let shared = 0;
		while (
			shared < length &&
			shared < current.parts.length &&
			(caseInsensitive
				? first.parts[shared].toLowerCase() === current.parts[shared].toLowerCase()
				: first.parts[shared] === current.parts[shared])
		) {
			shared += 1;
		}
		return shared;
	}, first.parts.length);
	if (commonLength < 0) return null;

	const parts = first.parts.slice(0, commonLength);
	if (parts.length === 0 && first.rootDisplay === '' && values.length > 1) return null;
	let result = first.rootDisplay;
	if (parts.length > 0) {
		if (result && !result.endsWith('/')) result += '/';
		result += parts.join('/');
	}
	return first.separator === '\\' ? result.replaceAll('/', '\\') : result;
}

function normalizeSegments(segs: string[], isAbs: string | boolean): string[] {
  const stack: string[] = [];
  for (const segment of segs) {
    if (segment === '.') continue;
    if (segment === '..') {
      if (stack.length > 0 && stack.at(-1) !== '..') stack.pop();
      else if (!isAbs) stack.push('..');
      continue;
    }
    stack.push(segment);
  }
  return stack;
}

/**
 * Strip a trailing `?query` (and any embedded query before the hash) from a
 * path-like href. CommonMark treats everything before `#` as the path part,
 * but real local files don't have `?query` — markdown sometimes uses it as
 * a cache-buster (`./img.png?v=2`). 静默丢掉。
 */
export function stripQuery(pathPart: string): string {
  const q = pathPart.indexOf('?');
  return q >= 0 ? pathPart.slice(0, q) : pathPart;
}

/**
 * Detect href that targets the containing directory itself (`.` / `./` / `.\`).
 * 由 markdown 的 `[here](.)` 触发，应交给 reveal_in_file_manager。
 */
export function isCurrentDirHref(href: string): boolean {
  return href === '.' || href === './' || href === '.\\';
}

/** 大小写敏感感知的 startsWith：Windows 绝对路径不区分大小写，POSIX 区分。 */
export function pathStartsWith(child: string, parent: string): boolean {
  if (!child || !parent) return false;
  const c = normalizePath(child);
  const p = normalizePath(trimTrailingSeparators(parent));
  if (c.length < p.length) return false;
  const isWin = /^[a-zA-Z]:[\\/]/.test(p);
  const head = c.slice(0, p.length);
  if (isWin) {
    if (head.toLowerCase() !== p.toLowerCase()) return false;
  } else if (head !== p) return false;
  if (c.length === p.length) return true;
  const next = c[p.length];
  return next === '/' || next === '\\';
}
