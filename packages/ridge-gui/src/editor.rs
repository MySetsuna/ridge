//! Editor slice 1 (CHG-151): open / edit / dirty tracking / conditional save
//! through the kernel fs command surface (the same chain the CLI and remote
//! use). Reads and saves run on one-shot background threads — the GUI never
//! blocks on I/O. Conflict-safe saving: `write_file_if_unchanged` verifies a
//! SHA-256 precondition, so a file changed under the editor produces an
//! explicit `FILE_CONFLICT` error that surfaces to the user, never a silent
//! overwrite. Binary files are flagged and refused for editing.

#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::{channel, Receiver};

#[cfg(not(target_arch = "wasm32"))]
use ridge_kernel::client;
#[cfg(not(target_arch = "wasm32"))]
use ridge_kernel::registry::KernelEndpoint;
#[cfg(not(target_arch = "wasm32"))]
use serde_json::{json, Value};
use sha2::Digest;

#[derive(Clone, Debug)]
pub struct EditorDoc {
    pub path: String,
    pub content: String,
    /// SHA-256 (hex) of the content as read; the save precondition.
    pub base_sha: String,
    /// The content as read: the base the inline diff compares against
    /// (CHG-168).
    pub base_content: String,
    pub is_binary: bool,
}

/// One inline-diff line verdict (CHG-168; CHG-190 rides the self-built
/// Myers engine — the old LCS cutoff is gone).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LineStatus {
    Added,
    Changed,
}

/// Line-level diff of `current` against `base`: one verdict per current
/// line plus how many base lines the alignment dropped. Document
/// semantics (test-pinned): a replacement shows as `Changed` AND counts
/// one drop; pure insertions are `Added`; matches stay `None`.
pub fn line_statuses(base: &str, current: &str) -> (Vec<Option<LineStatus>>, usize) {
    let old: Vec<&str> = base.lines().collect();
    let new: Vec<&str> = current.lines().collect();
    let (statuses, deleted) = crate::diff_engine::line_statuses(&old, &new);
    let mut drops = deleted;
    let mapped = statuses
        .into_iter()
        .map(|status| match status {
            Some(crate::diff_engine::LineStatus::Changed) => {
                drops += 1;
                Some(LineStatus::Changed)
            }
            Some(crate::diff_engine::LineStatus::Added) => Some(LineStatus::Added),
            Some(crate::diff_engine::LineStatus::Deleted) | None => None,
        })
        .collect();
    (mapped, drops)
}

/// Paint added/changed lines behind the syntax colors (CHG-168): splits
/// job sections at line boundaries and tints the marked ones.
pub fn apply_line_backgrounds(
    job: &mut eframe::egui::text::LayoutJob,
    statuses: &[Option<LineStatus>],
) {
    use eframe::egui::Color32;
    if statuses.iter().all(Option::is_none) {
        return;
    }
    let added = Color32::from_rgba_unmultiplied(46, 125, 74, 96);
    let changed = Color32::from_rgba_unmultiplied(151, 117, 32, 96);
    // Line start char offsets in the job text.
    let mut line_starts = vec![0usize];
    for (index, ch) in job.text.char_indices() {
        if ch == '\n' {
            line_starts.push(index + 1);
        }
    }
    let line_of = |char_index: usize| -> usize {
        match line_starts.binary_search(&char_index) {
            Ok(line) => line,
            Err(position) => position.saturating_sub(1),
        }
    };
    let sections = std::mem::take(&mut job.sections);
    use eframe::egui::text::ByteIndex;
    for mut section in sections {
        let start: usize = section.byte_range.start.into();
        let end: usize = section.byte_range.end.into();
        let mut cursor = start;
        while cursor < end {
            let line = line_of(cursor);
            let next_boundary = line_starts
                .get(line + 1)
                .copied()
                .unwrap_or(job.text.len() + 1)
                .min(end);
            let mut piece = section.clone();
            piece.byte_range = ByteIndex(cursor)..ByteIndex(next_boundary);
            if let Some(status) = statuses.get(line).copied().flatten() {
                piece.format.background = match status {
                    LineStatus::Added => added,
                    LineStatus::Changed => changed,
                };
            }
            job.sections.push(piece);
            cursor = next_boundary;
        }
    }
}

#[derive(Debug)]
#[cfg(not(target_arch = "wasm32"))]
pub enum EditorReply {
    Opened(EditorDoc),
    Saved { path: String },
    Failed { error: String },
}

#[cfg(not(target_arch = "wasm32"))]
pub struct EditorService {
    endpoint: KernelEndpoint,
    rx: Option<Receiver<EditorReply>>,
}

pub fn sha256_hex(content: &str) -> String {
    format!("{:x}", sha2::Sha256::digest(content.as_bytes()))
}

#[cfg(not(target_arch = "wasm32"))]
fn command(endpoint: &KernelEndpoint, method: &str, args: Value) -> Result<Value, String> {
    let request = json!({
        "method": method,
        "args": args,
        "native": true,
        "roots": [],
        "connectionId": uuid::Uuid::new_v4(),
    });
    let response =
        client::request_json(endpoint, "POST", "/v1/domain/commands", Some(&request))
            .map_err(|error| error.to_string())?;
    if response.get("ok").and_then(|value| value.as_bool()) == Some(true) {
        Ok(response.get("value").cloned().unwrap_or(response))
    } else {
        let error = response
            .get("error")
            .map(|error| error.to_string())
            .unwrap_or_else(|| response.to_string());
        Err(error)
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl EditorService {
    pub fn new(endpoint: KernelEndpoint) -> Self {
        Self {
            endpoint,
            rx: None,
        }
    }

    /// Background open via `read_file_for_editor`.
    pub fn open(&mut self, path: String) {
        let endpoint = self.endpoint.clone();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let reply = match command(&endpoint, "read_file_for_editor", json!({"path": path})) {
                Ok(value) => {
                    let content = value
                        .get("content")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string();
                    let is_binary = value
                        .get("is_binary")
                        .or_else(|| value.get("isBinary"))
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    EditorReply::Opened(EditorDoc {
                        path,
                        base_sha: sha256_hex(&content),
                        base_content: content.clone(),
                        content,
                        is_binary,
                    })
                }
                Err(error) => EditorReply::Failed { error },
            };
            let _ = tx.send(reply);
        });
    }

    /// Background conditional save: the SHA-256 of the content we opened is
    /// the precondition; a concurrent external edit yields FILE_CONFLICT.
    pub fn save(&mut self, path: String, content: String, base_sha: String) {
        let endpoint = self.endpoint.clone();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let reply = match command(
                &endpoint,
                "write_file_if_unchanged",
                json!({"path": path, "content": content, "expectedHash": base_sha}),
            ) {
                Ok(_) => EditorReply::Saved { path },
                Err(error) => EditorReply::Failed { error },
            };
            let _ = tx.send(reply);
        });
    }

    /// Non-blocking drain of the newest reply.
    pub fn poll(&mut self) -> Option<EditorReply> {
        let mut latest = None;
        if let Some(rx) = &self.rx {
            while let Ok(reply) = rx.try_recv() {
                latest = Some(reply);
            }
        }
        latest
    }
}

/// Replace every occurrence; returns (new text, replacement count). An empty
/// pattern changes nothing (count 0) — never a destructive surprise.
pub fn replace_all(
    text: &str,
    find: &str,
    replace: &str,
    case_sensitive: bool,
) -> (String, usize) {
    if find.is_empty() {
        return (text.to_string(), 0);
    }
    let (haystack, pattern): (String, String) = if case_sensitive {
        (text.to_string(), find.to_string())
    } else {
        (text.to_lowercase(), find.to_lowercase())
    };
    let mut out = String::with_capacity(text.len());
    let mut count = 0usize;
    let mut cursor = 0usize;
    while let Some(offset) = haystack[cursor..].find(&pattern) {
        let start = cursor + offset;
        out.push_str(&text[cursor..start]);
        out.push_str(replace);
        cursor = start + pattern.len();
        count += 1;
    }
    out.push_str(&text[cursor..]);
    (out, count)
}

/// Language name for the highlighter from the file extension.
pub fn language_for(path: &str) -> &'static str {
    match std::path::Path::new(path)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
    {
        "rs" => "rust",
        "ts" | "js" | "tsx" | "jsx" => "javascript",
        "json" => "json",
        "md" => "markdown",
        "toml" => "toml",
        "py" => "python",
        _ => "plain text",
    }
}

/// Editor body widget at the default font size (CHG-148 entry point).
pub fn draw_editor_body(
    ui: &mut eframe::egui::Ui,
    doc: &mut EditorDoc,
) -> eframe::egui::Response {
    let mut cursor = 0usize;
    draw_editor_body_sized(ui, doc, 13.0, &mut cursor)
}

/// The byte span of the line containing `offset`.
fn byte_span_of_line(text: &str, offset: usize) -> (usize, usize) {
    let offset = offset.min(text.len());
    let start = text[..offset].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let end = text[offset..]
        .find('\n')
        .map(|i| offset + i)
        .unwrap_or(text.len());
    (start, end)
}

/// Fill byte spans behind the syntax colors (CHG-190): splits job
/// sections at span boundaries and tints the covered ones.
fn split_and_fill(
    job: &mut eframe::egui::text::LayoutJob,
    spans: &[(usize, usize)],
    fill: eframe::egui::Color32,
) {
    use eframe::egui::text::ByteIndex;
    if spans.is_empty() {
        return;
    }
    let sections = std::mem::take(&mut job.sections);
    for section in sections {
        let start: usize = section.byte_range.start.into();
        let end: usize = section.byte_range.end.into();
        let mut cursor = start;
        while cursor < end {
            // Next cut: the nearest span boundary ahead (or section end).
            let mut next = end;
            let mut covered = false;
            for (s, e) in spans {
                if cursor >= *s && cursor < *e {
                    covered = true;
                    next = next.min(*e);
                } else if *s > cursor {
                    next = next.min(*s);
                }
            }
            let mut piece = section.clone();
            piece.byte_range = ByteIndex(cursor)..ByteIndex(next);
            if covered {
                piece.format.background = fill;
            }
            job.sections.push(piece);
            cursor = next;
        }
    }
}

/// Editor body widget: monospace multi-line text with real syntect syntax
/// highlighting (egui_extras memoized layout job through the TextEdit
/// layouter), dirty tracking, a line-number gutter, current-line and
/// bracket-pair highlights (CHG-190). `cursor` tracks the caret byte
/// offset across frames (egui exposes the caret after render).
pub fn draw_editor_body_sized(
    ui: &mut eframe::egui::Ui,
    doc: &mut EditorDoc,
    font_size: f32,
    cursor: &mut usize,
) -> eframe::egui::Response {
    let font_size = font_size.clamp(8.0, 32.0);
    let language = language_for(&doc.path).to_string();
    let (statuses, deleted) = line_statuses(&doc.base_content, &doc.content);
    // Bracket pair at the caret + the caret's line (one frame lag is the
    // egui edit-widget contract).
    let brackets = crate::diff_engine::matching_bracket(&doc.content, *cursor)
        .map(|(open, close)| [(open, open + 1), (close, close + 1)])
        .unwrap_or_default();
    let caret_line = byte_span_of_line(&doc.content, *cursor);
    let statuses_for_job = statuses.clone();
    let mut layouter = move |ui: &eframe::egui::Ui,
                             text: &dyn eframe::egui::text_edit::TextBuffer,
                             _wrap_width: f32| {
        let code = text.as_str().to_string();
        let theme = egui_extras::syntax_highlighting::CodeTheme::default();
        let mut job = egui_extras::syntax_highlighting::highlight(
            ui.ctx(),
            ui.style(),
            &theme,
            &code,
            &language,
        );
        apply_line_backgrounds(&mut job, &statuses_for_job);
        split_and_fill(
            &mut job,
            &[caret_line],
            eframe::egui::Color32::from_gray(255).gamma_multiply(0.05),
        );
        split_and_fill(
            &mut job,
            &brackets,
            eframe::egui::Color32::from_rgb(0x36, 0xc2, 0x6e).gamma_multiply(0.45),
        );
        // Unwrapped rows keep the gutter numbers aligned (CHG-190).
        job.wrap.max_width = f32::INFINITY;
        ui.fonts_mut(|fonts| fonts.layout_job(job))
    };
    let total_lines = doc.content.split('\n').count();
    let row_h = ui.fonts_mut(|fonts| fonts.row_height(&eframe::egui::FontId::monospace(font_size)));
    let mut output = None;
    ui.horizontal_top(|ui| {
        // Line-number gutter.
        let gutter_w = 26.0 + (total_lines as f32).log10().max(1.0) * font_size * 0.7;
        let height = total_lines as f32 * row_h + 14.0;
        let (gutter_rect, _) = ui.allocate_exact_size(
            eframe::egui::vec2(gutter_w, height),
            eframe::egui::Sense::hover(),
        );
        let painter = ui.painter_at(gutter_rect);
        for (index, status) in statuses.iter().enumerate() {
            let y = gutter_rect.min.y + 6.0 + index as f32 * row_h;
            let color = match status {
                Some(LineStatus::Added) => eframe::egui::Color32::from_rgb(0x3f, 0xb9, 0x50),
                Some(LineStatus::Changed) => eframe::egui::Color32::from_rgb(0xd2, 0x99, 0x22),
                None => eframe::egui::Color32::GRAY,
            };
            painter.text(
                eframe::egui::pos2(gutter_rect.max.x - 6.0, y),
                eframe::egui::Align2::RIGHT_TOP,
                format!("{}", index + 1),
                eframe::egui::FontId::monospace(font_size),
                color,
            );
        }
        output = Some(
            eframe::egui::TextEdit::multiline(&mut doc.content)
                .font(eframe::egui::FontId::monospace(font_size))
                .code_editor()
                .desired_rows(total_lines.max(2))
                .lock_focus(true)
                .layouter(&mut layouter)
                .show(ui),
        );
    });
    let output = output.expect("editor body rendered");
    if let Some(range) = output.cursor_range {
        let char_index: usize = range.primary.index.into();
        *cursor = doc
            .content
            .char_indices()
            .nth(char_index)
            .map(|(byte, _)| byte)
            .unwrap_or(doc.content.len());
    }
    let response = output.response.response;
    if deleted > 0 {
        ui.small(crate::i18n::t_fmt(
            "editor.dropped_fmt",
            &[("deleted", &deleted.to_string())],
        ));
    }
    response
}

/// Find/replace bar state for the editor pane.
#[derive(Default)]
pub struct FindReplace {
    pub find: String,
    pub replace: String,
    pub case_sensitive: bool,
}

/// Draw the find/replace bar; returns true when "replace all" was pressed.
pub fn draw_find_replace(ui: &mut eframe::egui::Ui, state: &mut FindReplace) -> bool {
    ui.horizontal(|ui| {
        ui.label(crate::i18n::t("editor.find"));
        ui.text_edit_singleline(&mut state.find);
        ui.label(crate::i18n::t("editor.replace"));
        ui.text_edit_singleline(&mut state.replace);
        ui.checkbox(&mut state.case_sensitive, crate::i18n::t("editor.case"));
        ui.button(crate::i18n::t("editor.replace_all")).clicked()
    })
    .inner
}
