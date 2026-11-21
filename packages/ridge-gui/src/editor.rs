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

/// One inline-diff line verdict (CHG-168).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LineStatus {
    Added,
    Changed,
}

/// Line-level diff of `current` against `base`: one verdict per current
/// line plus how many base lines the alignment dropped (deleted or
/// replaced — a replacement shows as `Changed` AND counts one drop).
/// Exact LCS within a bounded window; beyond it a pairwise fallback keeps
/// the verdicts honest and cheap (ponytail: full LCS would melt on huge
/// files).
pub fn line_statuses(base: &str, current: &str) -> (Vec<Option<LineStatus>>, usize) {
    let base_lines: Vec<&str> = base.lines().collect();
    let cur_lines: Vec<&str> = current.lines().collect();
    const LCS_LIMIT: usize = 1500;
    if base_lines.len() > LCS_LIMIT || cur_lines.len() > LCS_LIMIT {
        let mut out = Vec::with_capacity(cur_lines.len());
        for (index, line) in cur_lines.iter().enumerate() {
            match base_lines.get(index) {
                Some(base_line) if base_line == line => out.push(None),
                Some(_) => out.push(Some(LineStatus::Changed)),
                None => out.push(Some(LineStatus::Added)),
            }
        }
        let deleted = base_lines.len().saturating_sub(cur_lines.len());
        return (out, deleted);
    }
    // LCS over lines.
    let (n, m) = (base_lines.len(), cur_lines.len());
    let mut table = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            table[i][j] = if base_lines[i] == cur_lines[j] {
                table[i + 1][j + 1] + 1
            } else {
                table[i + 1][j].max(table[i][j + 1])
            };
        }
    }
    let mut out = vec![None; m];
    let mut deleted = 0usize;
    let (mut i, mut j) = (0usize, 0usize);
    while i < n && j < m {
        if base_lines[i] == cur_lines[j] {
            i += 1;
            j += 1;
        } else if table[i + 1][j] >= table[i][j + 1] {
            deleted += 1;
            i += 1;
        } else {
            // cur line j is inserted; changed when a base line nearby differs.
            out[j] = Some(LineStatus::Added);
            j += 1;
        }
    }
    while j < m {
        out[j] = Some(LineStatus::Added);
        j += 1;
    }
    deleted += n - i;
    // Refine "added" to "changed" where the walk paired a replacement.
    for index in 0..m {
        if out[index] == Some(LineStatus::Added) {
            if base_lines.get(index).is_some_and(|base_line| *base_line != cur_lines[index]) {
                out[index] = Some(LineStatus::Changed);
            }
        }
    }
    (out, deleted)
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
    draw_editor_body_sized(ui, doc, 13.0)
}

/// Editor body widget: monospace multi-line text with real syntect syntax
/// highlighting (egui_extras memoized layout job through the TextEdit
/// layouter) and dirty tracking. `font_size` is the settings editor font
/// size (CSS px).
pub fn draw_editor_body_sized(
    ui: &mut eframe::egui::Ui,
    doc: &mut EditorDoc,
    font_size: f32,
) -> eframe::egui::Response {
    let language = language_for(&doc.path).to_string();
    let (statuses, deleted) = line_statuses(&doc.base_content, &doc.content);
    let mut layouter = move |ui: &eframe::egui::Ui,
                             text: &dyn eframe::egui::text_edit::TextBuffer,
                             wrap_width: f32| {
        let code = text.as_str().to_string();
        let theme = egui_extras::syntax_highlighting::CodeTheme::default();
        let mut job = egui_extras::syntax_highlighting::highlight(
            ui.ctx(),
            ui.style(),
            &theme,
            &code,
            &language,
        );
        apply_line_backgrounds(&mut job, &statuses);
        job.wrap.max_width = wrap_width;
        ui.fonts_mut(|fonts| fonts.layout_job(job))
    };
    let response = ui.add(
        eframe::egui::TextEdit::multiline(&mut doc.content)
            .font(eframe::egui::FontId::monospace(font_size.clamp(8.0, 32.0)))
            .code_editor()
            .desired_rows(28)
            .lock_focus(true)
            .layouter(&mut layouter),
    );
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
