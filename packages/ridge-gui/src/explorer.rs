//! File explorer (CHG-170): the tauri-era file tree over the kernel's
//! paged `fs.list` — lazy expansion, "load more" accumulation and
//! gitignore-grayed rows. Pure tree model plus a one-shot background
//! fetch service; renaming, multi-select and hover-expand come later.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{channel, Receiver};

use eframe::egui;
use ridge_client::KernelEndpoint;
use serde_json::Value;

/// One listed entry (the kernel's FileNode projection).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileRow {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub ignored: bool,
}

/// One page of directory children.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DirPage {
    pub entries: Vec<FileRow>,
    pub has_more: bool,
    pub total: usize,
}

/// A visible tree row: flattened with its depth for indentation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeRow {
    pub depth: usize,
    pub row: FileRow,
}

/// Parse one kernel `fs.list` response body.
pub fn parse_page(value: &Value) -> Result<DirPage, String> {
    if value.get("ok").and_then(Value::as_bool) != Some(true) {
        return Err(value
            .get("error")
            .map(|error| error.to_string())
            .unwrap_or_else(|| value.to_string()));
    }
    let page = &value["page"];
    let entries = page
        .get("entries")
        .and_then(Value::as_array)
        .ok_or_else(|| "fs.list page missing entries".to_string())?
        .iter()
        .map(|entry| FileRow {
            name: entry["name"].as_str().unwrap_or_default().to_string(),
            path: entry["path"].as_str().unwrap_or_default().to_string(),
            is_dir: entry["is_dir"].as_bool().unwrap_or(false),
            ignored: entry["is_ignored"].as_bool().unwrap_or(false),
        })
        .collect();
    Ok(DirPage {
        entries,
        has_more: page["has_more"].as_bool().unwrap_or(false),
        total: page["total"].as_u64().unwrap_or(0) as usize,
    })
}

/// Percent-encode a filesystem path for the query string.
pub fn encode_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for byte in path.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' | b'\\' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Fetch one page synchronously (the UI wraps it in a background thread).
pub fn fetch_page(
    endpoint: &KernelEndpoint,
    path: &str,
    offset: usize,
    limit: usize,
) -> Result<DirPage, String> {
    let value = ridge_kernel::client::request_json(
        endpoint,
        "GET",
        &format!(
            "/v1/domain/fs/list?path={}&offset={offset}&limit={limit}",
            encode_path(path)
        ),
        None,
    )
    .map_err(|error| error.to_string())?;
    parse_page(&value)
}

/// The tree model: which directories are open and what each has loaded.
#[derive(Default)]
pub struct ExplorerState {
    pub expanded: HashSet<String>,
    pub pages: HashMap<String, Vec<FileRow>>,
    pub has_more: HashMap<String, bool>,
    pub total: HashMap<String, usize>,
    pub error: Option<String>,
    /// Inline create/rename editing (CHG-188).
    pub editing: Option<InlineEdit>,
    /// Cut/copy clipboard: (path, cut?).
    pub clipboard: Option<(String, bool)>,
    /// Keyboard cursor + multi-select (CHG-195).
    pub select: crate::explorer_ops::SelectState,
    /// Files riding the current row drag (CHG-195).
    pub dragging: Option<Vec<String>>,
}

/// A pending background fetch (the view hands these to the service).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FetchRequest {
    pub path: String,
    pub offset: usize,
    pub limit: usize,
}

impl ExplorerState {
    pub const PAGE: usize = 200;

    /// Toggle a directory open/closed. Expanding fetches only when the
    /// directory has never been loaded (a loaded-but-empty directory is
    /// warm and needs no request).
    pub fn toggle(&mut self, path: &str) -> Option<FetchRequest> {
        if self.expanded.remove(path) {
            return None;
        }
        self.expanded.insert(path.to_string());
        if !self.pages.contains_key(path) {
            Some(FetchRequest {
                path: path.to_string(),
                offset: 0,
                limit: Self::PAGE,
            })
        } else {
            None
        }
    }

    /// The "load more" request for a directory with unloaded pages.
    pub fn more(&self, path: &str) -> Option<FetchRequest> {
        if self.has_more.get(path).copied().unwrap_or(false) {
            Some(FetchRequest {
                path: path.to_string(),
                offset: self.pages.get(path).map(Vec::len).unwrap_or(0),
                limit: Self::PAGE,
            })
        } else {
            None
        }
    }

    /// Ingest a fetched page (append on "load more", replace on refresh).
    pub fn ingest(&mut self, path: &str, page: DirPage, append: bool) {
        let mut entries = page.entries;
        entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then(a.name.cmp(&b.name)));
        if append {
            self.pages.entry(path.to_string()).or_default().extend(entries);
        } else {
            self.pages.insert(path.to_string(), entries);
        }
        self.has_more.insert(path.to_string(), page.has_more);
        self.total.insert(path.to_string(), page.total);
    }

    /// Flattened visible rows: depth-first over expanded directories.
    pub fn rows(&self, root: &str) -> Vec<TreeRow> {
        let mut out = Vec::new();
        self.append_rows(root, 0, &mut out);
        out
    }

    fn append_rows(&self, dir: &str, depth: usize, out: &mut Vec<TreeRow>) {
        let Some(rows) = self.pages.get(dir) else {
            return;
        };
        for row in rows {
            out.push(TreeRow {
                depth,
                row: row.clone(),
            });
            if row.is_dir && self.expanded.contains(&row.path) {
                self.append_rows(&row.path, depth + 1, out);
            }
        }
    }
}

/// One-shot background fetch of one page (mirrors the panel services).
pub struct ExplorerService {
    endpoint: KernelEndpoint,
    rx: Option<Receiver<(String, bool, Result<DirPage, String>)>>,
    fs_rx: Option<Receiver<Result<(), String>>>,
}

impl ExplorerService {
    pub fn new(endpoint: KernelEndpoint) -> Self {
        Self {
            endpoint,
            rx: None,
            fs_rx: None,
        }
    }

    /// Fire a file operation off-thread (CHG-188); completion arrives
    /// through `poll_fs`.
    pub fn act(&mut self, action: &FsAction) {
        let endpoint = self.endpoint.clone();
        let (method, args) = fs_request(action);
        let body = crate::search_service::command_request(
            method,
            args,
            &[],
            &uuid::Uuid::new_v4().to_string(),
        );
        let (tx, rx) = channel();
        self.fs_rx = Some(rx);
        std::thread::spawn(move || {
            let result = match ridge_kernel::client::request_json(
                &endpoint,
                "POST",
                "/v1/domain/commands",
                Some(&body),
            ) {
                Ok(value) if value.get("ok").and_then(Value::as_bool) == Some(true) => Ok(()),
                Ok(value) => Err(value
                    .pointer("/error/message")
                    .and_then(Value::as_str)
                    .unwrap_or("fs operation failed")
                    .to_string()),
                Err(error) => Err(error.to_string()),
            };
            let _ = tx.send(result);
        });
    }

    /// Non-blocking drain of the newest fs outcome.
    pub fn poll_fs(&mut self) -> Option<Result<(), String>> {
        let mut latest = None;
        if let Some(rx) = &self.fs_rx {
            while let Ok(result) = rx.try_recv() {
                latest = Some(result);
            }
        }
        latest
    }

    /// Fetch `request`; results carry (dir path, append flag, page).
    pub fn fetch(&mut self, request: FetchRequest) {
        let endpoint = self.endpoint.clone();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        let append = request.offset > 0;
        std::thread::spawn(move || {
            let result = fetch_page(&endpoint, &request.path, request.offset, request.limit);
            let _ = tx.send((request.path, append, result));
        });
    }

    /// Single-consumer poll of the latest fetch result.
    pub fn poll(&mut self) -> Option<(String, bool, Result<DirPage, String>)> {
        let rx = self.rx.as_ref()?;
        let mut latest = None;
        while let Ok(result) = rx.try_recv() {
            latest = Some(result);
        }
        latest
    }
}

/// Row context-menu items (CHG-188): the tauri-era Explorer menus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowAction {
    Open,
    NewFile,
    NewFolder,
    Rename,
    Delete,
    CopyPath,
    Cut,
    CopyFile,
    Paste,
    SearchInFolder,
}

pub fn row_menu_items(is_dir: bool) -> &'static [(&'static str, RowAction)] {
    if is_dir {
        &[
            ("menu.new_file", RowAction::NewFile),
            ("menu.new_folder", RowAction::NewFolder),
            ("menu.rename", RowAction::Rename),
            ("menu.delete", RowAction::Delete),
            ("menu.copy_path", RowAction::CopyPath),
            ("menu.cut", RowAction::Cut),
            ("menu.copy", RowAction::CopyFile),
            ("menu.paste", RowAction::Paste),
            ("menu.search_in_folder", RowAction::SearchInFolder),
        ]
    } else {
        &[
            ("menu.open", RowAction::Open),
            ("menu.rename", RowAction::Rename),
            ("menu.delete", RowAction::Delete),
            ("menu.copy_path", RowAction::CopyPath),
            ("menu.cut", RowAction::Cut),
            ("menu.copy", RowAction::CopyFile),
            ("menu.search_in_folder", RowAction::SearchInFolder),
        ]
    }
}

fn draw_inline_edit(ui: &mut egui::Ui, actions: &mut Vec<ExplorerAction>, state: &mut ExplorerState) {
    let mut commit = false;
    let mut cancel = false;
    if let Some(edit) = &mut state.editing {
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            let response = ui.add(
                egui::TextEdit::singleline(&mut edit.draft)
                    .desired_width(180.0)
                    .font(egui::TextStyle::Small),
            );
            response.request_focus();
            if response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                commit = true;
            }
            if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                cancel = true;
            }
        });
    }
    if commit {
        if let Some(action) = state.editing.as_ref().and_then(InlineEdit::action) {
            actions.push(ExplorerAction::Fs(action));
        }
        state.editing = None;
    } else if cancel {
        state.editing = None;
    }
}

/// Draw the explorer tree; returns the actions the app must perform
/// (CHG-188: open, fetch, file ops, search scoping, delete confirms).
pub fn draw(
    ui: &mut egui::Ui,
    root: &str,
    state: &mut ExplorerState,
) -> Vec<ExplorerAction> {
    let mut actions = Vec::new();
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(crate::i18n::t("explorer.title"))
                .size(crate::ui_kit::TEXT_SM)
                .weak(),
        );
    });
    ui.separator();
    if !state.pages.contains_key(root) && !state.expanded.contains(root) {
        state.expanded.insert(root.to_string());
        actions.push(ExplorerAction::Fetch(FetchRequest {
            path: root.to_string(),
            offset: 0,
            limit: ExplorerState::PAGE,
        }));
    }
    egui::ScrollArea::vertical().show(ui, |ui| {
        let rows = state.rows(root);
        if rows.is_empty() {
            crate::ui_kit::empty_state(ui, crate::i18n::t("explorer.empty"));
        }
        let paths: Vec<String> = rows.iter().map(|row| row.row.path.clone()).collect();
        // Root keyboard coordinator (CHG-195): arrows/Home/End walk the
        // rows while the tree holds focus; Enter activates.
        let mut activate_cursor = false;
        if state.select.focused {
            let count = rows.len();
            if ui
                .input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown))
            {
                state.select.move_by(count, true);
            }
            if ui
                .input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp))
            {
                state.select.move_by(count, false);
            }
            if ui
                .input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Home))
            {
                state.select.move_edge(count, false);
            }
            if ui
                .input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::End))
            {
                state.select.move_edge(count, true);
            }
            if ui
                .input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter))
            {
                activate_cursor = true;
            }
        }
        // Drag payload + folder drop target (CHG-195).

        let mut drop_dir: Option<String> = None;
        // Inline create slot: after the anchor's last descendant.
        let mut create_at = None;
        if let Some(edit) = &state.editing {
            if edit.rename_from.is_none() {
                let anchor_index = rows.iter().position(|row| row.row.path == edit.anchor);
                create_at = Some(match anchor_index {
                    Some(index) => {
                        let depth = rows[index].depth;
                        let mut end = index + 1;
                        while end < rows.len() && rows[end].depth > depth {
                            end += 1;
                        }
                        end
                    }
                    None => rows.len(),
                });
            }
        }
        for (index, tree_row) in rows.iter().enumerate() {
            if create_at == Some(index) {
                draw_inline_edit(ui, &mut actions, state);
            }
            let TreeRow { depth, row } = tree_row;
            let renaming = state
                .editing
                .as_ref()
                .and_then(|edit| edit.rename_from.as_deref())
                == Some(row.path.as_str());
            if renaming {
                draw_inline_edit(ui, &mut actions, state);
                continue;
            }
            // CHG-185/188: hover rows, dir/file icons, inline editing.
            let (rect, response) = crate::ui_kit::hover_row(ui);
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(*depth as f32 * 12.0);
                    // Vector chevron (CHG-192): no text-glyph markers.
                    let (chev_rect, _) =
                        ui.allocate_exact_size(egui::vec2(12.0, 14.0), egui::Sense::hover());
                    if row.is_dir {
                        crate::ui_kit::paint_chevron(
                            ui.painter(),
                            chev_rect,
                            state.expanded.contains(&row.path),
                            ui.visuals().widgets.noninteractive.fg_stroke.color,
                        );
                    }
                    let icon = if row.is_dir {
                        crate::ui_kit::Icon::Folder
                    } else {
                        crate::ui_kit::Icon::Doc
                    };
                    let (icon_rect, _) =
                        ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                    let tint = if row.ignored {
                        ui.visuals().widgets.noninteractive.fg_stroke.color
                    } else {
                        ui.visuals().text_color()
                    };
                    crate::ui_kit::paint_icon(ui.painter(), icon_rect, icon, tint);
                    let mut text =
                        egui::RichText::new(&row.name).size(crate::ui_kit::TEXT_SM);
                    if row.ignored {
                        text = text.weak();
                    }
                    ui.add(egui::Label::new(text).selectable(false));
                });
            });
            if state.select.cursor == Some(index) {
                ui.painter().rect_filled(
                    rect,
                    crate::ui_kit::RADIUS_SM,
                    ui.visuals().selection.bg_fill.gamma_multiply(0.30),
                );
            }
            if response.clicked() {
                state.select.focused = true;
                let (ctrl, shift) = ui.input(|input| (input.modifiers.ctrl, input.modifiers.shift));
                state.select.click(index, &row.path, ctrl, shift, &paths);
                if row.is_dir {
                    if let Some(request) = state.toggle(&row.path) {
                        actions.push(ExplorerAction::Fetch(request));
                    }
                } else {
                    actions.push(ExplorerAction::Open(row.path.clone()));
                }
            }
            if activate_cursor && state.select.cursor == Some(index) {
                if row.is_dir {
                    if let Some(request) = state.toggle(&row.path) {
                        actions.push(ExplorerAction::Fetch(request));
                    }
                } else {
                    actions.push(ExplorerAction::Open(row.path.clone()));
                }
            }
            // Drag source (CHG-195): the selection rides together.
            if response.dragged() {
                let drag_paths = if state.select.selected.contains(&row.path) {
                    state.select.selected.iter().cloned().collect()
                } else {
                    vec![row.path.clone()]
                };
                state.dragging = Some(drag_paths.clone());
                actions.push(ExplorerAction::Drag(
                    crate::explorer_ops::DragPayload { paths: drag_paths },
                ));
            }
            // Drop target (CHG-195): hover a folder during a drag.
            if row.is_dir && response.hovered() {
                drop_dir = Some(row.path.clone());
            }
            // The tauri-era row context menus (CHG-172/188).
            response.context_menu(|ui| {
                for (key, action) in row_menu_items(row.is_dir) {
                    if ui.button(crate::i18n::t(key)).clicked() {
                        match action {
                            RowAction::Open => {
                                actions.push(ExplorerAction::Open(row.path.clone()))
                            }
                            RowAction::NewFile | RowAction::NewFolder => {
                                state.editing = Some(InlineEdit {
                                    anchor: if row.is_dir {
                                        row.path.clone()
                                    } else {
                                        row.path
                                            .rsplit_once(['/', '\\'])
                                            .map(|(p, _)| p.to_string())
                                            .unwrap_or_else(|| root.to_string())
                                    },
                                    rename_from: None,
                                    is_dir: *action == RowAction::NewFolder,
                                    draft: String::new(),
                                });
                            }
                            RowAction::Rename => {
                                state.editing = Some(InlineEdit {
                                    anchor: row.path.clone(),
                                    rename_from: Some(row.path.clone()),
                                    is_dir: row.is_dir,
                                    draft: row.name.clone(),
                                });
                            }
                            RowAction::Delete => {
                                actions.push(ExplorerAction::ConfirmDelete(row.path.clone()))
                            }
                            RowAction::CopyPath => {
                                ui.ctx().copy_text(row.path.clone());
                            }
                            RowAction::Cut => {
                                state.clipboard = Some((row.path.clone(), true));
                            }
                            RowAction::CopyFile => {
                                state.clipboard = Some((row.path.clone(), false));
                            }
                            RowAction::Paste => {
                                if let Some((from, cut)) = state.clipboard.clone() {
                                    let name = from
                                        .rsplit_once(['/', '\\'])
                                        .map(|(_, n)| n.to_string())
                                        .unwrap_or_else(|| from.clone());
                                    let to = join_child(&row.path, &name);
                                    actions.push(ExplorerAction::Fs(if cut {
                                        state.clipboard = None;
                                        FsAction::Move { from, to }
                                    } else {
                                        FsAction::Copy { from, to }
                                    }));
                                }
                            }
                            RowAction::SearchInFolder => {
                                let rel = row.path.strip_prefix(root).unwrap_or(&row.path);
                                actions
                                    .push(ExplorerAction::SearchInFolder(rel.to_string()));
                            }
                        }
                        ui.close();
                    }
                }
            });
        }
        if create_at == Some(rows.len()) {
            draw_inline_edit(ui, &mut actions, state);
        }
        // Drop on a folder row moves the dragged paths (CHG-195).
        if ui.input(|input| input.pointer.any_released()) {
            if let (Some(paths), Some(dir)) = (state.dragging.clone(), drop_dir) {
                for from in &paths {
                    let name = from.rsplit_once(['/', '\\']).map(|(_, n)| n).unwrap_or(from);
                    actions.push(ExplorerAction::Fs(FsAction::Move {
                        from: from.clone(),
                        to: join_child(&dir, name),
                    }));
                }
            }
            state.dragging = None;
        }
        if state.has_more.values().any(|more| *more) {
            for (path, more) in &state.has_more {
                if *more {
                    if ui.small_button(crate::i18n::t("explorer.load_more")).clicked() {
                        if let Some(request) = state.more(path) {
                            actions.push(ExplorerAction::Fetch(request));
                        }
                    }
                }
            }
        }
        if let Some(error) = &state.error {
            ui.colored_label(egui::Color32::LIGHT_RED, error.clone());
        }
    });
    actions
}
// ── File operations live in explorer_ops (CHG-195 split) ──────────

pub use crate::explorer_ops::{fs_request, join_child, FsAction, InlineEdit};

/// What one interaction with the tree asks the app to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExplorerAction {
    Open(String),
    Fetch(FetchRequest),
    Fs(FsAction),
    /// Scope the search section under this directory.
    SearchInFolder(String),
    /// Destructive: the app confirms before issuing `Fs(Delete)`.
    ConfirmDelete(String),
    /// A drag payload in flight (CHG-195).
    Drag(crate::explorer_ops::DragPayload),
}
