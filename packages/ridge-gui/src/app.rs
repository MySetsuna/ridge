//! The egui application shell: a workspace split tree over real Host panes.
//! The focused pane owns the keyboard/IME stream; switching resets the
//! previous pane's input state so pending bytes and IME anchors never leak.

use eframe::egui;
use std::collections::{HashMap, VecDeque};

use ridge_client::ids::{PaneId, PaneKey, WorkspaceId};
use ridge_client::{HostCommand, HostEvent, HostLink};

use crate::diff_view::{self, DiffService, FileDiff};
use crate::editor::{self, EditorDoc, EditorReply, EditorService, FindReplace};
use crate::git_panel::{GitService, GitSnapshot};
use crate::settings::{parse_hotkey, Settings, SettingsStore, ThemeChoice};
use crate::markdown_view::{self, Block as MdBlock};
use crate::search_bar::{SearchBar, SearchJump};
use crate::term_view::TermView;
use crate::workspace::{Axis, Layout, Rect as SplitRect};

const RECENT_LINES: usize = 200;
const DRAIN_BUDGET: usize = 128;
const CELL_W: f32 = 8.0;
const CELL_H: f32 = 16.0;

struct PaneSlot {
    key: Option<PaneKey>,
    view: Option<TermView>,
    pending: VecDeque<Vec<u8>>,
}

impl PaneSlot {
    fn fresh() -> Self {
        Self {
            key: None,
            view: None,
            pending: VecDeque::new(),
        }
    }
}

pub struct RidgeApp {
    link: Option<HostLink>,
    next_cmd: u64,
    status: String,
    runtime_epoch: Option<String>,
    output_bytes: u64,
    events_seen: u64,
    recent: VecDeque<String>,
    recent_bytes: usize,
    last_error: Option<String>,
    layout: Layout,
    panes: HashMap<usize, PaneSlot>,
    focused: usize,
    pending_spawn: VecDeque<usize>,
    git: Option<GitService>,
    git_snapshot: Option<GitSnapshot>,
    show_git: bool,
    store: SettingsStore,
    settings: Settings,
    search: SearchBar,
    show_search: bool,
    search_edit: String,
    show_md: bool,
    md_path: String,
    md_rx: Option<std::sync::mpsc::Receiver<Vec<MdBlock>>>,
    md_blocks: Option<Vec<MdBlock>>,
    show_ed: bool,
    git_endpoint: ridge_client::KernelEndpoint,
    ed_path: String,
    editor: Option<EditorService>,
    doc: Option<EditorDoc>,
    doc_dirty: bool,
    ed_status: String,
    find_replace: FindReplace,
    show_diff: bool,
    diff_path: String,
    diff_staged: bool,
    diff: Option<DiffService>,
    diff_view: Option<FileDiff>,
    diff_status: String,
}

impl RidgeApp {
    pub fn new(link: HostLink, endpoint: ridge_client::KernelEndpoint) -> Self {
        let mut panes = HashMap::new();
        panes.insert(0, PaneSlot::fresh());
        let git_endpoint = endpoint.clone();
        let git = Some(GitService::new(
            endpoint,
            std::env::temp_dir().display().to_string(),
        ));
        let settings_dir = std::env::var("LOCALAPPDATA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| std::env::temp_dir())
            .join("ridge-gui");
        let store = SettingsStore::new(settings_dir.join("settings.json"));
        let settings = store.load();
        Self {
            link: Some(link),
            next_cmd: 1,
            status: "connecting".into(),
            runtime_epoch: None,
            output_bytes: 0,
            events_seen: 0,
            recent: VecDeque::new(),
            recent_bytes: 0,
            last_error: None,
            layout: Layout::single(),
            panes,
            focused: 0,
            pending_spawn: VecDeque::new(),
            git,
            git_snapshot: None,
            show_git: false,
            store,
            settings,
            search: SearchBar::new(),
            show_search: false,
            search_edit: String::new(),
            show_md: false,
            md_path: String::new(),
            md_rx: None,
            md_blocks: None,
            show_ed: false,
            git_endpoint,
            ed_path: String::new(),
            editor: None,
            doc: None,
            doc_dirty: false,
            ed_status: String::new(),
            find_replace: FindReplace::default(),
            show_diff: false,
            diff_path: String::new(),
            diff_staged: false,
            diff: None,
            diff_view: None,
            diff_status: String::new(),
        }
    }

    fn fresh_id(&mut self) -> CommandId {
        let id = CommandId(self.next_cmd);
        self.next_cmd += 1;
        id
    }

    fn dispatch(&mut self, command: HostCommand) {
        let Some(link) = self.link.as_ref() else {
            self.last_error = Some("host link is gone".into());
            return;
        };
        if let Err(error) = link.send(command) {
            self.last_error = Some(error);
        }
    }

    fn push_recent(&mut self, text: &str) {
        for line in text.split('\n') {
            let line = line.trim_end_matches('\r');
            if line.is_empty() {
                continue;
            }
            self.recent.push_back(line.to_string());
            self.recent_bytes += line.len();
            while self.recent.len() > RECENT_LINES || self.recent_bytes > 64 * 1024 {
                match self.recent.pop_front() {
                    Some(old) => self.recent_bytes = self.recent_bytes.saturating_sub(old.len()),
                    None => break,
                }
            }
        }
    }

    /// Focus moves keyboard ownership; the leaving pane drops pending input
    /// and its IME anchor (goal §四).
    fn focus(&mut self, slot: usize) {
        if self.focused != slot {
            if let Some(previous) = self.panes.get_mut(&self.focused) {
                if let Some(view) = &mut previous.view {
                    view.reset_input();
                }
            }
            self.focused = slot;
        }
    }

    fn request_spawn(&mut self, slot: usize) {
        let id = self.fresh_id();
        self.dispatch(HostCommand::SpawnTerminal {
            id,
            workspace: WorkspaceId::new(),
            pane: PaneId::new(),
            entry: "dashboard".into(),
            cwd: std::env::temp_dir().display().to_string(),
        });
        self.pending_spawn.push_back(slot);
    }

    fn split_and_spawn(&mut self, axis: Axis) {
        if let Some(slot) = self.layout.split(self.focused, axis) {
            self.panes.insert(slot, PaneSlot::fresh());
            self.focus(slot);
            self.request_spawn(slot);
        }
    }

    fn close_focused(&mut self) {
        if self.panes.len() <= 1 {
            return;
        }
        let slot = self.focused;
        let key = self.panes.get(&slot).and_then(|pane| pane.key);
        if let Some(key) = key {
            let id = self.fresh_id();
            self.dispatch(HostCommand::DestroyPane { id, pane: key });
        } else {
            self.finish_close(slot);
        }
    }

    fn finish_close(&mut self, slot: usize) {
        self.panes.remove(&slot);
        self.layout.close(slot);
        if self.focused == slot {
            self.focused = *self.panes.keys().next().unwrap_or(&0);
        }
    }

    /// One search navigation step: scroll the focused view to the match and
    /// paint the hit through the existing selection overlay.
    fn search_step(&mut self, forward: bool) {
        let Some(entry) = self.panes.get_mut(&self.focused) else {
            return;
        };
        let Some(view) = &mut entry.view else {
            return;
        };
        let current_offset =
            ridge_term::presentation::RenderTerminal::scroll_offset(view.terminal());
        let jump: Option<SearchJump> = if forward {
            self.search.next(view.terminal())
        } else {
            self.search.prev(view.terminal())
        };
        if let Some(jump) = jump {
            let delta = jump.scroll_offset as f32 - current_offset as f32;
            if delta.abs() > 0.5 {
                view.scroll_wheel(delta);
            }
            if let Some(range) = jump.highlight {
                let cell_w = 8.0;
                let cell_h = 16.0;
                view.selection_begin(
                    range.start.col as f32 * cell_w + 1.0,
                    range.start.row as f32 * cell_h + 1.0,
                );
                view.selection_drag(
                    range.end.col as f32 * cell_w + 1.0,
                    range.end.row as f32 * cell_h + 1.0,
                );
            }
            self.status = format!("match {}/{}", jump.active_index + 1, jump.match_count);
        }
    }

    fn drain_events(&mut self) {
        let Some(link) = self.link.as_ref() else {
            return;
        };
        for event in link.drain_events(DRAIN_BUDGET) {
            self.events_seen += 1;
            match event {
                HostEvent::Connected { runtime_epoch } => {
                    self.status = format!("connected (epoch {runtime_epoch})");
                    self.runtime_epoch = Some(runtime_epoch.to_string());
                    self.request_spawn(0);
                }
                HostEvent::PaneReady { pane, cols, rows } => {
                    self.status = format!("pane ready {cols}x{rows}");
                    if let Some(slot) = self.pending_spawn.pop_front() {
                        if let Some(entry) = self.panes.get_mut(&slot) {
                            entry.key = Some(pane);
                        }
                    }
                }
                HostEvent::Output { pane, bytes } => {
                    self.output_bytes += bytes.len() as u64;
                    let text = String::from_utf8_lossy(&bytes);
                    self.push_recent(&text);
                    for entry in self.panes.values_mut() {
                        if entry.key == Some(pane) {
                            if let Some(view) = &mut entry.view {
                                view.feed(&bytes);
                            } else if entry.pending.len() < 64 {
                                entry.pending.push_back(bytes.clone());
                            }
                            break;
                        }
                    }
                }
                HostEvent::PaneClosed { pane } => {
                    let slot = self
                        .panes
                        .iter()
                        .find(|(_, entry)| entry.key == Some(pane))
                        .map(|(slot, _)| *slot);
                    if let Some(slot) = slot {
                        self.finish_close(slot);
                    }
                }
                HostEvent::CommandFinished {
                    ok: false,
                    error,
                    ..
                } => {
                    self.last_error = error.or(Some("command failed".into()));
                }
                HostEvent::CommandFinished { .. } => {}
                HostEvent::Lagged { .. } => {}
                HostEvent::Fault { context, error } => {
                    self.last_error = Some(format!("{context}: {error}"));
                }
                HostEvent::Detached { reason } => {
                    self.status = format!("detached ({reason})");
                }
            }
        }
    }
}

use ridge_client::ids::CommandId;

impl eframe::App for RidgeApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.drain_events();
        // Theme chrome follows the persisted choice.
        match self.settings.theme {
            ThemeChoice::Dark => ui.ctx().set_visuals(egui::Visuals::dark()),
            ThemeChoice::Light => ui.ctx().set_visuals(egui::Visuals::light()),
        }
        // Configurable hotkeys (settings keymap).
        let actions: [&str; 4] = [
            "split_horizontal",
            "split_vertical",
            "close_pane",
            "toggle_git",
        ];
        for action in actions {
            if let Some(label) = self.settings.keymap.get(action).cloned() {
                if let Some((modifiers, key)) = parse_hotkey(&label) {
                    if ui.input_mut(|input| input.consume_key(modifiers, key)) {
                        match action {
                            "split_horizontal" => self.split_and_spawn(Axis::Horizontal),
                            "split_vertical" => self.split_and_spawn(Axis::Vertical),
                            "close_pane" => self.close_focused(),
                            "toggle_git" => self.show_git = !self.show_git,
                            _ => {}
                        }
                    }
                }
            }
        }
        let state = frame.wgpu_render_state();

        egui::Panel::top("toolbar").show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.status);
                ui.separator();
                if ui.button("split →").clicked() {
                    self.split_and_spawn(Axis::Horizontal);
                }
                if ui.button("split ↓").clicked() {
                    self.split_and_spawn(Axis::Vertical);
                }
                if ui.button("close pane").clicked() {
                    self.close_focused();
                }
                ui.separator();
                if ui.button("git").clicked() {
                    self.show_git = !self.show_git;
                    if self.show_git {
                        if let Some(git) = &mut self.git {
                            git.refresh();
                        }
                    }
                }
                if self.show_git && ui.button("refresh").clicked() {
                    if let Some(git) = &mut self.git {
                        git.refresh();
                    }
                }
                if ui.input_mut(|input| {
                    input.consume_key(egui::Modifiers::CTRL, egui::Key::F)
                }) {
                    self.show_search = !self.show_search;
                }
                if ui.button("md").clicked() {
                    self.show_md = !self.show_md;
                }
                if ui.button("ed").clicked() {
                    self.show_ed = !self.show_ed;
                }
                if ui.button("diff").clicked() {
                    self.show_diff = !self.show_diff;
                }
                if ui
                    .button(match self.settings.theme {
                        ThemeChoice::Dark => "theme: dark",
                        ThemeChoice::Light => "theme: light",
                    })
                    .clicked()
                {
                    self.settings.theme = match self.settings.theme {
                        ThemeChoice::Dark => ThemeChoice::Light,
                        ThemeChoice::Light => ThemeChoice::Dark,
                    };
                    if let Err(error) = self.store.save(&self.settings) {
                        self.last_error = Some(error);
                    }
                }
            });
        });

        if self.show_search {
            egui::Panel::top("search_bar").show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label("find:");
                    let response = ui.text_edit_singleline(&mut self.search_edit);
                    if response.changed() {
                        self.search.query = self.search_edit.clone();
                        if let Some(entry) = self.panes.get(&self.focused) {
                            if let Some(view) = &entry.view {
                                let count = self.search.reindex(view.terminal());
                                self.status = format!("search: {count} matches");
                            }
                        }
                    }
                    if ui.button("prev").clicked() {
                        self.search_step(false);
                    }
                    if ui.button("next").clicked() {
                        self.search_step(true);
                    }
                    ui.label(format!("{} matches", self.search.match_count()));
                });
            });
        }
        if let Some(git) = &mut self.git {
            if let Some(snapshot) = git.poll() {
                self.git_snapshot = Some(snapshot);
            }
        }
        if self.show_git {
            egui::Panel::right("git_panel").show_inside(ui, |ui| {
                GitService::draw(ui, self.git_snapshot.as_ref());
            });
        }

        if self.show_md {
            egui::Panel::right("md_panel").show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label("file:");
                    ui.text_edit_singleline(&mut self.md_path);
                    if ui.button("load").clicked() {
                        let path = self.md_path.clone();
                        let (tx, rx) = std::sync::mpsc::channel();
                        self.md_rx = Some(rx);
                        std::thread::spawn(move || {
                            let source =
                                std::fs::read_to_string(&path).unwrap_or_default();
                            let _ = tx.send(markdown_view::parse(&source));
                        });
                    }
                });
                ui.separator();
                if let Some(rx) = &self.md_rx {
                    while let Ok(blocks) = rx.try_recv() {
                        self.md_blocks = Some(blocks);
                    }
                }
                if let Some(blocks) = &self.md_blocks {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        markdown_view::render(ui, blocks);
                    });
                }
            });
        }
        if self.show_ed {
            egui::Panel::right("ed_panel").show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label("file:");
                    ui.text_edit_singleline(&mut self.ed_path);
                    if ui.button("open").clicked() {
                        if self.editor.is_none() {
                            self.editor = Some(EditorService::new(
                                self.git_endpoint.clone(),
                            ));
                        }
                        if let Some(editor) = &mut self.editor {
                            self.doc_dirty = false;
                            editor.open(self.ed_path.clone());
                        }
                    }
                    let save = ui.add_enabled(
                        self.doc.is_some() && self.doc_dirty,
                        eframe::egui::Button::new("save"),
                    );
                    if save.clicked() {
                        if let (Some(editor), Some(doc)) =
                            (&mut self.editor, &self.doc)
                        {
                            editor.save(
                                doc.path.clone(),
                                doc.content.clone(),
                                doc.base_sha.clone(),
                            );
                        }
                    }
                    if self.doc_dirty {
                        ui.label("(modified)");
                    }
                });
                ui.label(&self.ed_status);
                if let Some(editor) = &mut self.editor {
                    while let Some(reply) = editor.poll() {
                        match reply {
                            EditorReply::Opened(doc) => {
                                if doc.is_binary {
                                    self.ed_status =
                                        format!("{} is binary — not editable", doc.path);
                                    self.doc = None;
                                } else {
                                    self.ed_status = format!("opened {}", doc.path);
                                    self.doc = Some(doc);
                                    self.doc_dirty = false;
                                }
                            }
                            EditorReply::Saved { path } => {
                                self.ed_status = format!("saved {path}");
                                self.doc_dirty = false;
                                if let Some(doc) = &mut self.doc {
                                    doc.base_sha =
                                        editor::sha256_hex(&doc.content.clone());
                                }
                            }
                            EditorReply::Failed { error } => {
                                self.ed_status = error;
                            }
                        }
                    }
                }
                if let Some(doc) = &mut self.doc {
                    if editor::draw_find_replace(ui, &mut self.find_replace) {
                        let (text, count) = editor::replace_all(
                            &doc.content,
                            &self.find_replace.find,
                            &self.find_replace.replace,
                            self.find_replace.case_sensitive,
                        );
                        doc.content = text;
                        self.doc_dirty = self.doc_dirty || count > 0;
                        self.ed_status = format!("replaced {count} occurrences");
                    }
                    let response = editor::draw_editor_body(ui, doc);
                    if response.changed() {
                        self.doc_dirty = true;
                    }
                }
            });
        }
        if self.show_diff {
            egui::Panel::right("diff_panel").show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label("file:");
                    ui.text_edit_singleline(&mut self.diff_path);
                    if ui
                        .selectable_label(self.diff_staged, "staged")
                        .clicked()
                    {
                        self.diff_staged = !self.diff_staged;
                    }
                    if ui.button("fetch").clicked() {
                        if self.diff.is_none() {
                            self.diff = Some(DiffService::new(self.git_endpoint.clone()));
                        }
                        if let Some(service) = &mut self.diff {
                            let repo = std::env::temp_dir().display().to_string();
                            service.fetch(
                                repo,
                                self.diff_path.clone(),
                                self.diff_staged,
                            );
                        }
                    }
                });
                ui.label(&self.diff_status);
                if let Some(service) = &mut self.diff {
                    while let Some(result) = service.poll() {
                        match result {
                            Ok(diff) => self.diff_view = Some(diff),
                            Err(error) => self.diff_status = error,
                        }
                    }
                }
                if let Some(diff) = &self.diff_view {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        diff_view::render(ui, diff);
                    });
                }
            });
        }
        egui::CentralPanel::default().show_inside(ui, |ui| {
            let area = ui.max_rect();
            let split_rect = SplitRect {
                x: area.min.x,
                y: area.min.y,
                w: area.width(),
                h: area.height(),
            };

            if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                if ui.input(|i| i.pointer.primary_down()) {
                    if let Some((path, _)) = self.layout.splitter_at(split_rect, pos.x, pos.y) {
                        self.layout.drag_splitter(&path, split_rect, pos.x, pos.y);
                    }
                }
            }

            let rects = self.layout.rects(split_rect);
            for (slot, rect) in rects {
                let egui_rect = egui::Rect::from_min_max(
                    egui::pos2(rect.x, rect.y),
                    egui::pos2(rect.x + rect.w, rect.y + rect.h),
                );
                let id = ui.id().with(("term_leaf", slot));
                let response = ui.interact(egui_rect, id, egui::Sense::click());
                if response.clicked() {
                    self.focus(slot);
                }
                if self.focused == slot {
                    ui.painter().rect_stroke(
                        egui_rect,
                        0.0,
                        egui::Stroke::new(1.0, ui.visuals().selection.bg_fill),
                        egui::StrokeKind::Inside,
                    );
                }
                ui.scope_builder(egui::UiBuilder::new().max_rect(egui_rect), |ui| {
                    if let Some(state) = &state {
                        let entry = self.panes.entry(slot).or_insert_with(PaneSlot::fresh);
                        if entry.key.is_some() && entry.view.is_none() {
                            match TermView::new(state, 80, 24, CELL_W, CELL_H, 1.0) {
                                Ok(mut view) => {
                                    let pending: Vec<Vec<u8>> = entry.pending.drain(..).collect();
                                    for bytes in pending {
                                        view.feed(&bytes);
                                    }
                                    entry.view = Some(view);
                                }
                                Err(error) => {
                                    self.last_error = Some(format!("term view: {error}"));
                                }
                            }
                        }
                        if let Some(view) = &mut entry.view {
                            view.show(ui, state);
                        } else {
                            ui.label("(pane connecting…)");
                        }
                    } else {
                        ui.label("wgpu render state unavailable");
                    }
                });
            }

            let events: Vec<egui::Event> = ui.ctx().input(|i| i.events.clone());
            let mut stdin_bytes: Vec<u8> = Vec::new();
            let mut target: Option<PaneKey> = None;
            if let Some(entry) = self.panes.get_mut(&self.focused) {
                if let Some(view) = &mut entry.view {
                    stdin_bytes = view.process_events(&events);
                    target = entry.key;
                }
            }
            if !stdin_bytes.is_empty() {
                if let Some(pane) = target {
                    let id = self.fresh_id();
                    self.dispatch(HostCommand::WriteStdin {
                        id,
                        pane,
                        bytes: stdin_bytes,
                    });
                }
            }
        });

        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(200));
    }
}
