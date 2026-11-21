//! Diff engine (CHG-190): a self-built Myers line diff (O(ND), no LCS
//! row cutoff), replace-pair line statuses and word-level intraline
//! diffs (CJK per character, Latin per word) — plus the editor's bracket
//! matcher. Pure and deterministic.

/// One line-level diff op.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DiffOp {
    Equal { old: usize, new: usize },
    Delete { old: usize },
    Insert { new: usize },
}

/// Myers O(ND) line diff over any equatable sequence (the greedy
/// forward pass with a trace-snapshot backtrack).
pub fn myers_diff<T: PartialEq>(old: &[T], new: &[T]) -> Vec<DiffOp> {
    let n = old.len() as isize;
    let m = new.len() as isize;
    let max = (n + m) as usize;
    if max == 0 {
        return Vec::new();
    }
    let offset = (n + m) as isize;
    let mut v = vec![0isize; 2 * max + 1];
    let mut trace: Vec<Vec<isize>> = Vec::new();
    let mut d_end = 0usize;
    'outer: for d in 0..=max as isize {
        trace.push(v.clone());
        let mut k = -d;
        while k <= d {
            let idx = (k + offset) as usize;
            let mut x = if k == -d || (k != d && v[idx - 1] < v[idx + 1]) {
                v[idx + 1]
            } else {
                v[idx - 1] + 1
            };
            let mut y = x - k;
            while x < n && y < m && old[x as usize] == new[y as usize] {
                x += 1;
                y += 1;
            }
            v[idx] = x;
            if x >= n && y >= m {
                d_end = d as usize;
                break 'outer;
            }
            k += 2;
        }
    }
    // Backtrack the edit path.
    let mut out_rev: Vec<DiffOp> = Vec::new();
    let (mut x, mut y) = (n, m);
    for d in (0..=d_end).rev() {
        let v = &trace[d];
        let k = x - y;
        let idx = (k + offset) as usize;
        let prev_k = if k == -(d as isize) || (k != d as isize && v[idx - 1] < v[idx + 1]) {
            k + 1
        } else {
            k - 1
        };
        let prev_x = v[(prev_k + offset) as usize];
        let prev_y = prev_x - prev_k;
        while x > prev_x && y > prev_y {
            out_rev.push(DiffOp::Equal {
                old: (x - 1) as usize,
                new: (y - 1) as usize,
            });
            x -= 1;
            y -= 1;
        }
        if d > 0 {
            if x == prev_x {
                out_rev.push(DiffOp::Insert {
                    new: (y - 1) as usize,
                });
            } else {
                out_rev.push(DiffOp::Delete {
                    old: (x - 1) as usize,
                });
            }
        }
        x = prev_x;
        y = prev_y;
    }
    out_rev.reverse();
    out_rev
}

/// Per-line editor status (the gutter / diff coloring).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LineStatus {
    Added,
    Changed,
    Deleted,
}

/// Derive per-new-line statuses plus the deleted-line count. A delete
/// immediately paired with an insert collapses into `Changed` (the old
/// document semantics); bare inserts are `Added`, bare deletes count.
pub fn line_statuses(old: &[&str], new: &[&str]) -> (Vec<Option<LineStatus>>, usize) {
    let ops = myers_diff(old, new);
    let mut statuses = vec![None; new.len()];
    let mut deleted = 0usize;
    let mut index = 0usize;
    while index < ops.len() {
        match ops[index] {
            DiffOp::Equal { new: n, .. } => {
                statuses[n] = None;
                index += 1;
            }
            _ => {
                // Collect one contiguous delete/insert run.
                let run_start = index;
                let mut del = 0usize;
                let mut ins = 0usize;
                while index < ops.len() {
                    match ops[index] {
                        DiffOp::Delete { .. } => {
                            del += 1;
                            index += 1;
                        }
                        DiffOp::Insert { .. } => {
                            ins += 1;
                            index += 1;
                        }
                        _ => break,
                    }
                }
                let paired = del.min(ins);
                // Assign statuses over the run's insertions in order.
                let mut pair_i = 0usize;
                for op in &ops[run_start..index] {
                    if let DiffOp::Insert { new: n } = *op {
                        statuses[n] = Some(if pair_i < paired {
                            LineStatus::Changed
                        } else {
                            LineStatus::Added
                        });
                        pair_i += 1;
                    }
                }
                deleted += del.saturating_sub(ins);
            }
        }
    }
    (statuses, deleted)
}

/// A changed-byte span (half-open byte offsets).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

/// Word-level intraline diff: changed byte spans on each side. CJK
/// characters tokenize individually, Latin runs as words.
pub fn word_diff(old: &str, new: &str) -> (Vec<Span>, Vec<Span>) {
    let old_tokens = tokenize(old);
    let new_tokens = tokenize(new);
    let old_strs: Vec<&str> = old_tokens
        .iter()
        .map(|&(start, len)| &old[start..start + len])
        .collect();
    let new_strs: Vec<&str> = new_tokens
        .iter()
        .map(|&(start, len)| &new[start..start + len])
        .collect();
    let ops = myers_diff(&old_strs, &new_strs);
    let mut old_spans = Vec::new();
    let mut new_spans = Vec::new();
    for op in ops {
        match op {
            DiffOp::Delete { old: index } => {
                let (start, len) = old_tokens[index];
                push_span(&mut old_spans, start, start + len);
            }
            DiffOp::Insert { new: index } => {
                let (start, len) = new_tokens[index];
                push_span(&mut new_spans, start, start + len);
            }
            DiffOp::Equal { .. } => {}
        }
    }
    (old_spans, new_spans)
}

fn push_span(spans: &mut Vec<Span>, start: usize, end: usize) {
    if let Some(last) = spans.last_mut() {
        if last.end == start {
            last.end = end;
            return;
        }
    }
    spans.push(Span { start, end });
}

/// Tokenize to (byte offset, byte length) pieces: CJK chars alone, runs
/// of ASCII letters/digits as words, everything else per char.
fn tokenize(text: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() {
        let ch_len = utf8_len(bytes[index]);
        let ch = &text[index..index + ch_len];
        let c = ch.chars().next().unwrap_or('\0');
        if c.is_ascii_alphabetic() || c.is_ascii_digit() {
            let mut end = index + ch_len;
            while end < bytes.len() {
                let len = utf8_len(bytes[end]);
                let next = &text[end..end + len];
                let is_word = next
                    .chars()
                    .next()
                    .map(|c| c.is_ascii_alphabetic() || c.is_ascii_digit())
                    .unwrap_or(false);
                if !is_word {
                    break;
                }
                end += len;
            }
            out.push((index, end - index));
            index = end;
        } else {
            out.push((index, ch_len));
            index += ch_len;
        }
    }
    out
}

fn utf8_len(first: u8) -> usize {
    match first {
        0x00..=0x7f => 1,
        0xc0..=0xdf => 2,
        0xe0..=0xef => 3,
        _ => 4,
    }
}

/// The bracket pair enclosing/at `cursor` (byte offset): returns the two
/// bracket byte offsets. Raw nesting scan — brackets inside string
/// literals count too (the pragmatic editor contract).
pub fn matching_bracket(text: &str, cursor: usize) -> Option<(usize, usize)> {
    let bytes = text.as_bytes();
    let pairs = [(b'(', b')'), (b'[', b']'), (b'{', b'}')];
    let is_open = |b: u8| pairs.iter().any(|(open, _)| *open == b);
    let is_close = |b: u8| pairs.iter().any(|(_, close)| *close == b);
    let matching = |b: u8| -> Option<(u8, u8)> {
        pairs
            .iter()
            .copied()
            .find(|(open, close)| *open == b || *close == b)
    };
    // Prefer the bracket at/before the cursor.
    let mut candidates = Vec::new();
    if cursor < bytes.len() {
        candidates.push(cursor);
    }
    if cursor > 0 {
        candidates.push(cursor - 1);
    }
    for index in candidates {
        let b = bytes[index];
        if is_open(b) {
            let (_, close) = matching(b)?;
            let mut depth = 0i32;
            for (pos, other) in bytes.iter().enumerate().skip(index) {
                if *other == b {
                    depth += 1;
                } else if *other == close {
                    depth -= 1;
                    if depth == 0 {
                        return Some((index, pos));
                    }
                }
            }
        } else if is_close(b) {
            let (open, _) = matching(b)?;
            let mut depth = 0i32;
            for pos in (0..=index).rev() {
                if bytes[pos] == b {
                    depth += 1;
                } else if bytes[pos] == open {
                    depth -= 1;
                    if depth == 0 {
                        return Some((pos, index));
                    }
                }
            }
        }
    }
    None
}
