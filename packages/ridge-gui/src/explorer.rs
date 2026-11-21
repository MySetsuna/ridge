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
}

impl ExplorerService {
    pub fn new(endpoint: KernelEndpoint) -> Self {
        Self {
            endpoint,
            rx: None,
        }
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

/// Draw the explorer tree; returns the file path the user opened.
pub fn draw(
    ui: &mut egui::Ui,
    root: &str,
    state: &mut ExplorerState,
) -> (Option<String>, Vec<FetchRequest>) {
    let mut opened = None;
    let mut fetches = Vec::new();
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(crate::i18n::t("explorer.title")).size(11.0).weak());
    });
    ui.separator();
    if !state.pages.contains_key(root) && !state.expanded.contains(root) {
        state.expanded.insert(root.to_string());
        fetches.push(FetchRequest {
            path: root.to_string(),
            offset: 0,
            limit: ExplorerState::PAGE,
        });
    }
    egui::ScrollArea::vertical().show(ui, |ui| {
        let rows = state.rows(root);
        if rows.is_empty() {
            crate::ui_kit::empty_state(ui, crate::i18n::t("explorer.empty"));
        }
        for tree_row in rows {
            let TreeRow { depth, row } = tree_row;
            // CHG-185: hover-fill rows with dir/file icons.
            let (rect, response) = crate::ui_kit::hover_row(ui);
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(depth as f32 * 12.0);
                    let marker = if row.is_dir {
                        if state.expanded.contains(&row.path) {
                            "▾"
                        } else {
                            "▸"
                        }
                    } else {
                        " "
                    };
                    ui.label(egui::RichText::new(marker).size(crate::ui_kit::TEXT_SM).weak());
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
                    let mut text = egui::RichText::new(&row.name).size(crate::ui_kit::TEXT_SM);
                    if row.ignored {
                        text = text.weak();
                    }
                    ui.add(egui::Label::new(text).selectable(false));
                });
            });
            if response.clicked() {
                if row.is_dir {
                    if let Some(request) = state.toggle(&row.path) {
                        fetches.push(request);
                    }
                } else {
                    opened = Some(row.path.clone());
                }
            }
                // The tauri-era row context menu (CHG-172).
                response.context_menu(|ui| {
                    for (label, action) in crate::titlebar::explorer_menu_items(row.is_dir) {
                        if ui.button(crate::i18n::t(label)).clicked() {
                            match action {
                                crate::titlebar::ExplorerMenuAction::Open => {
                                    if !row.is_dir {
                                        opened = Some(row.path.clone());
                                    }
                                }
                                crate::titlebar::ExplorerMenuAction::CopyPath => {
                                    ui.ctx().copy_text(row.path.clone());
                                }
                            }
                            ui.close();
                        }
                    }
                });
        }
        if state.has_more.values().any(|more| *more) {
            for (path, more) in &state.has_more {
                if *more {
                    if ui.small_button(crate::i18n::t("explorer.load_more")).clicked() {
                        if let Some(request) = state.more(path) {
                            fetches.push(request);
                        }
                    }
                }
            }
        }
        if let Some(error) = &state.error {
            ui.colored_label(egui::Color32::LIGHT_RED, error.clone());
        }
    });
    (opened, fetches)
}
