//! The egui application shell: a workspace split tree over real Host panes.
//! The focused pane owns the keyboard/IME stream; switching resets the
//! previous pane's input state so pending bytes and IME anchors never leak.

use eframe::egui;
use std::collections::{HashMap, VecDeque};

use ridge_client::ids::{PaneId, PaneKey, WorkspaceId};
use ridge_client::transport::LinkPort;
use ridge_client::{HostCommand, HostEvent, HostLink};

#[cfg(not(target_arch = "wasm32"))]
use crate::commune_panel::{self, ApprovalService, ApprovalView, CommuneService, RosterView};
#[cfg(not(target_arch = "wasm32"))]
use crate::commune_history::{HistoryService, HistoryView};
#[cfg(not(target_arch = "wasm32"))]
use crate::commune_topology::{DispatchState, TopologyService, TopologyView};
#[cfg(not(target_arch = "wasm32"))]
use crate::diff_view::{self, DiffService, FileDiff};
use crate::editor::{self, FindReplace};
#[cfg(not(target_arch = "wasm32"))]
use crate::editor::{EditorReply, EditorService};
use crate::editor_tabs::EditorTabs;
#[cfg(not(target_arch = "wasm32"))]
use crate::git_panel::{GitAction, GitPanelState, GitService, GitSnapshot};
#[cfg(not(target_arch = "wasm32"))]
use crate::search_service::SearchService;
#[cfg(not(target_arch = "wasm32"))]
use crate::search_view::SearchViewState;
#[cfg(not(target_arch = "wasm32"))]
use crate::hosts_panel::{HostsAction, HostsPanelState, HostsService};
use crate::dialog_toast::{DialogState, ToastKind, Toasts};
use crate::settings::{parse_hotkey, Settings, SettingsStore};
use crate::settings_panel::SettingsPanel;
use crate::markdown_view::{self, Block as MdBlock};
use crate::search_bar::{SearchBar, SearchJump};
use crate::term_view::{TermHost, TermView};
use crate::workspace::{Axis, Layout, Rect as SplitRect};
use crate::workspace_manager::{PaneSlot, WorkspaceAction, WorkspaceManager, WorkspaceStash};

const RECENT_LINES: usize = 200;
/// Reference cell metrics at the 14 px default; other sizes scale from
/// `Settings::cell_metrics` (CHG-173).
pub const CELL_W: f32 = 8.0;
pub const CELL_H: f32 = 16.0;

/// One frame's pane dispatches (CHG-183): PTY resizes plus gesture bytes
/// destined for the pane under the pointer (mouse reporting is never
/// restricted to the keyboard-focused pane). CHG-186 adds body-menu
/// actions (the pane body context menu lives inside the shared body
/// draw).
#[derive(Default)]
pub struct PaneFramePlan {
    pub resizes: Vec<(PaneKey, u16, u16)>,
    pub stdin: Vec<(PaneKey, Vec<u8>)>,
    /// Body-menu actions with their originating pane slot (CHG-186).
    pub menu: Vec<(usize, BodyAction)>,
}

/// Pane-body context-menu actions (CHG-186).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyAction {
    Copy,
    SelectAll,
    Clear,
    CopyCwd,
    CopyCwdRel,
    SplitRight,
    SplitDown,
    ClosePane,
}

/// Per-pane semantic state routed from kernel events (CHG-186).
#[derive(Default, Clone, Debug)]
pub struct PaneMeta {
    pub title: Option<String>,
    pub cwd: Option<String>,
    pub bell_at: Option<std::time::Instant>,
}

/// Title-bar colors from the theme's title-proc / title-sep / title-cwd
/// keys (CHG-186: finally wired to the pane header).
fn title_colors_of(settings: &Settings) -> (egui::Color32, egui::Color32, egui::Color32) {
    let (_, colors) = crate::theme_model::resolve(&settings.theme, &settings.custom_themes);
    let get = |key: &str, fallback: egui::Color32| {
        colors
            .get(key)
            .and_then(|value| crate::theme_model::parse_hex8(value))
            .map(|c| egui::Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]))
            .unwrap_or(fallback)
    };
    (
        get("title-proc", egui::Color32::from_rgb(0x36, 0xc2, 0x6e)),
        get("title-sep", egui::Color32::GRAY),
        get("title-cwd", egui::Color32::from_gray(0xc8)),
    )
}

/// Menu item label with its real keymap shortcut (CHG-189): the old
/// shell printed display-only hints — here the label carries the true
/// binding.
pub fn menu_item_label(label: &str, shortcut: Option<&str>) -> String {
    match shortcut {
        Some(keys) => format!("{label}    {keys}"),
        None => label.to_string(),
    }
}

/// The keymap action a menu key maps to (for shortcut hints).
pub fn menu_shortcut(key: &str) -> Option<&'static str> {
    Some(match key {
        "menu.split_right" | "app.split_right" => "split_horizontal",
        "menu.split_down" | "app.split_down" => "split_vertical",
        "menu.close_pane" => "close_pane",
        _ => return None,
    })
}

/// Sidebar sections (CHG-187): the activity-rail destinations.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SidebarSection {
    Files,
    Search,
    Git,
    Agents,
    Hosts,
}

impl SidebarSection {
    pub fn all() -> [SidebarSection; 5] {
        [
            SidebarSection::Files,
            SidebarSection::Search,
            SidebarSection::Git,
            SidebarSection::Agents,
            SidebarSection::Hosts,
        ]
    }

    pub fn nav_key(self) -> &'static str {
        match self {
            SidebarSection::Files => "app.explorer",
            SidebarSection::Search => "app.search",
            SidebarSection::Git => "app.git",
            SidebarSection::Agents => "app.commune",
            SidebarSection::Hosts => "app.hosts",
        }
    }

    pub fn icon(self) -> crate::ui_kit::Icon {
        match self {
            SidebarSection::Files => crate::ui_kit::Icon::Folder,
            SidebarSection::Search => crate::ui_kit::Icon::Search,
            SidebarSection::Git => crate::ui_kit::Icon::GitBranch,
            SidebarSection::Agents => crate::ui_kit::Icon::Commune,
            SidebarSection::Hosts => crate::ui_kit::Icon::Hosts,
        }
    }
}

/// Sidebar width rules (CHG-187): default 288, hard floor 160, max 80%
/// of the viewport.
pub const SIDEBAR_DEFAULT_W: f32 = 288.0;

pub fn clamp_sidebar_width(width: f32, viewport_w: f32) -> f32 {
    let max = (viewport_w * 0.8).max(160.0);
    width.clamp(160.0, max)
}

/// A drag under 20px collapses the sidebar (the old grip semantics).
pub fn collapses_at(width: f32) -> bool {
    width < 20.0
}

/// Normalize OSC 7 cwd payloads (CHG-186; 甄别: the old JS-layer
/// normalization redone right): `file://host/C:/x` → `C:/x`,
/// `file:///home/用户` → `/home/用户`; plain paths pass through and CJK
/// segments are never touched.
pub fn normalize_cwd(raw: &str) -> String {
    let rest = raw.strip_prefix("file://").unwrap_or(raw);
    let path = match rest.find('/') {
        Some(0) => rest,
        Some(index) => &rest[index..],
        None => return raw.to_string(),
    };
    let bytes = path.as_bytes();
    if bytes.len() >= 3 && bytes[0] == b'/' && bytes[2] == b':' {
        path[1..].to_string()
    } else {
        path.to_string()
    }
}

/// Cell grid that fits a pane allocation (CHG-168): the PTY and the view
/// follow the rendered rect, clamped to a usable minimum.
pub fn desired_grid(width: f32, height: f32, cell_w: f32, cell_h: f32) -> (u16, u16) {
    let cols = (width / cell_w) as u16;
    let rows = (height / cell_h) as u16;
    (cols.max(2), rows.max(2))
}

pub struct RidgeApp {
    link: Box<dyn LinkPort>,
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
    /// Pending spawns tagged with the owning workspace's stable uid and
    /// the generated Host workspace id (CHG-171): PaneReady routes home
    /// even when the UI switched away mid-creation.
    pending_spawn: VecDeque<(usize, usize, WorkspaceId)>,
    #[cfg(not(target_arch = "wasm32"))]
    git: Option<GitService>,
    #[cfg(not(target_arch = "wasm32"))]
    git_snapshot: Option<GitSnapshot>,
    #[cfg(not(target_arch = "wasm32"))]
    git_panel_state: GitPanelState,
    show_git: bool,
    /// Dock drag in flight (CHG-177): the pane being dragged.
    drag_pane: Option<usize>,
    /// Active mobile-shell section (CHG-178).
    mobile_section: crate::mobile::MobileSection,
    /// Per-pane semantic state from kernel events (CHG-186).
    pane_meta: HashMap<usize, PaneMeta>,
    /// Editor caret byte offset (CHG-190: bracket/current-line highlights).
    editor_cursor: usize,
    /// Active sidebar section (CHG-187).
    sidebar_section: SidebarSection,
    /// The resolved workspace root (CHG-200).
    root: String,
    /// Focus protocol state (CHG-183): (pane, in?) of the last emission.
    focus_state: Option<(usize, bool)>,
    /// Zoomed pane (CHG-183): double-clicked header = single-pane view.
    zoom_pane: Option<usize>,
    /// Last frame's pane rects (keyboard traversal geometry).
    last_rects: Vec<(usize, crate::workspace::Rect)>,
    #[cfg(not(target_arch = "wasm32"))]
    search_service: Option<SearchService>,
    #[cfg(not(target_arch = "wasm32"))]
    search_view: SearchViewState,
    show_search_panel: bool,
    #[cfg(not(target_arch = "wasm32"))]
    hosts_service: Option<HostsService>,
    #[cfg(not(target_arch = "wasm32"))]
    hosts: Option<Vec<ridge_core::remote::HostRecord>>,
    #[cfg(not(target_arch = "wasm32"))]
    hosts_state: HostsPanelState,
    show_hosts: bool,
    /// Modal dialog + toast queue (CHG-180).
    dialog: DialogState,
    toasts: Toasts,
    /// Host removal waiting on the confirm dialog.
    #[cfg(not(target_arch = "wasm32"))]
    pending_host_remove: Option<String>,
    /// Explorer deletion waiting on the confirm dialog (CHG-188).
    #[cfg(not(target_arch = "wasm32"))]
    pending_explorer_delete: Option<String>,
    /// Destructive git action waiting on the confirm dialog (CHG-194).
    #[cfg(not(target_arch = "wasm32"))]
    pending_git_action: Option<GitAction>,
    /// Files riding an explorer drag (CHG-195).
    #[cfg(not(target_arch = "wasm32"))]
    file_drag: Option<crate::explorer_ops::DragPayload>,
    /// ridge-cloud account + devices (CHG-202).
    #[cfg(not(target_arch = "wasm32"))]
    cloud_state: crate::cloud_panel::CloudState,
    #[cfg(not(target_arch = "wasm32"))]
    cloud_service: Option<crate::cloud_panel::CloudService>,
    #[cfg(not(target_arch = "wasm32"))]
    cloud_pending: Option<&'static str>,
    /// Attach awaiting a dock region pick (CHG-196).
    #[cfg(not(target_arch = "wasm32"))]
    dock_pick: Option<(String, String)>,
    /// Last seen commune history count (CHG-197 unread baseline).
    #[cfg(not(target_arch = "wasm32"))]
    commune_history_seen: usize,
    store: SettingsStore,
    settings: Settings,
    settings_panel: SettingsPanel,
    /// Debounced settings.json write stamp (panel edits can fire per frame).
    settings_dirty_at: Option<std::time::Instant>,
    search: SearchBar,
    show_search: bool,
    search_edit: String,
    show_md: bool,
    md_path: String,
    md_rx: Option<std::sync::mpsc::Receiver<Vec<MdBlock>>>,
    md_blocks: Option<Vec<MdBlock>>,
    show_ed: bool,
    #[cfg(not(target_arch = "wasm32"))]
    git_endpoint: ridge_client::KernelEndpoint,
    ed_path: String,
    #[cfg(not(target_arch = "wasm32"))]
    editor: Option<EditorService>,
    tabs: EditorTabs,
    ed_status: String,
    find_replace: FindReplace,
    show_commune: bool,
    #[cfg(not(target_arch = "wasm32"))]
    approvals: Option<ApprovalService>,
    #[cfg(not(target_arch = "wasm32"))]
    approval_view: Option<ApprovalView>,
    #[cfg(not(target_arch = "wasm32"))]
    commune: Option<CommuneService>,
    #[cfg(not(target_arch = "wasm32"))]
    commune_view: Option<RosterView>,
    #[cfg(not(target_arch = "wasm32"))]
    topology: Option<TopologyService>,
    #[cfg(not(target_arch = "wasm32"))]
    topology_view: Option<TopologyView>,
    #[cfg(not(target_arch = "wasm32"))]
    dispatch: DispatchState,
    #[cfg(not(target_arch = "wasm32"))]
    history: Option<HistoryService>,
    #[cfg(not(target_arch = "wasm32"))]
    history_view: Option<HistoryView>,
    /// Lifetime guard: the in-process kernel must outlive the window-builder
    /// closure (dropping it shut the kernel down and left every pane dead —
    /// caught by live desktop E2E, CHG-168).
    #[cfg(not(target_arch = "wasm32"))]
    kernel_guard: Option<Box<dyn std::any::Any>>,
    /// Crash recovery for the editor tabs (CHG-168): snapshots persist on
    /// change (throttled) and clear only on a clean exit.
    #[cfg(not(target_arch = "wasm32"))]
    recovery: Option<crate::editor_recovery::RecoveryStore>,
    #[cfg(not(target_arch = "wasm32"))]
    recovery_stamp: Option<u64>,
    #[cfg(not(target_arch = "wasm32"))]
    recovery_at: std::time::Instant,
    /// Multi-workspace model (CHG-169): the active workspace lives in the
    /// layout/panes/focused fields; inactive ones stash in the manager.
    manager: WorkspaceManager,
    ws_tabs_ui: crate::workspace_tabs::TabsUiState,
    ws_sidebar_ui: crate::workspace_sidebar::SidebarUiState,
    show_ws_sidebar: bool,
    #[cfg(not(target_arch = "wasm32"))]
    explorer: crate::explorer::ExplorerState,
    #[cfg(not(target_arch = "wasm32"))]
    explorer_service: Option<crate::explorer::ExplorerService>,
    #[cfg(not(target_arch = "wasm32"))]
    show_explorer: bool,
    quick_open: crate::quick_open::QuickOpenState,
    show_quick_open: bool,
    term_host: Option<std::rc::Rc<std::cell::RefCell<TermHost>>>,
    show_diff: bool,
    diff_path: String,
    diff_staged: bool,
    #[cfg(not(target_arch = "wasm32"))]
    diff: Option<DiffService>,
    #[cfg(not(target_arch = "wasm32"))]
    diff_view: Option<FileDiff>,
    diff_status: String,
}

impl RidgeApp {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn new(link: HostLink, endpoint: ridge_client::KernelEndpoint, root: String) -> Self {
        let mut panes = HashMap::new();
        panes.insert(0, PaneSlot::fresh());
        let git_endpoint = endpoint.clone();
        let search_service = Some(crate::search_service::SearchService::new(endpoint.clone()));
        let hosts_service = Some(HostsService::new(endpoint.clone()));
        let git = Some(GitService::new(endpoint.clone(), root.clone()));
        let (store, settings) = shared_settings();
        crate::i18n::set_locale_from_str(&settings.lang);
        // Crash recovery (CHG-168): reopen whatever the last crash left.
        let recovery = crate::editor_recovery::RecoveryStore::new(
            settings_dir().join("editor-recovery.json"),
        );
        let mut tabs = EditorTabs::new();
        let mut recovery_error = None;
        match recovery.load() {
            Ok(recovered) => tabs.restore(recovered),
            Err(error) => recovery_error = Some(error),
        }
        Self {
            link: Box::new(link),
            next_cmd: 1,
            status: "connecting".into(),
            runtime_epoch: None,
            output_bytes: 0,
            events_seen: 0,
            recent: VecDeque::new(),
            recent_bytes: 0,
            last_error: recovery_error,
            layout: Layout::single(),
            panes,
            focused: 0,
            pending_spawn: VecDeque::new(),
            git,
            git_snapshot: None,
            git_panel_state: GitPanelState::default(),
            show_git: false,
            search_service,
            search_view: Default::default(),
            show_search_panel: false,
            hosts_service,
            root: root.clone(),
            hosts: None,
            hosts_state: HostsPanelState::default(),
            show_hosts: false,
            dialog: DialogState::default(),
            toasts: Toasts::default(),
            pending_host_remove: None,
            pending_explorer_delete: None,
            pending_git_action: None,
            file_drag: None,
            cloud_state: crate::cloud_panel::CloudState {
                token: crate::cloud_panel::load_token(),
                ..Default::default()
            },
            cloud_service: Some(crate::cloud_panel::CloudService::new(endpoint)),
            cloud_pending: None,
            dock_pick: None,
            commune_history_seen: 0,
            drag_pane: None,
            mobile_section: crate::mobile::MobileSection::Terminal,
            pane_meta: HashMap::new(),
            editor_cursor: 0,
            sidebar_section: SidebarSection::Files,
            focus_state: None,
            zoom_pane: None,
            last_rects: Vec::new(),
            store,
            settings,
            settings_panel: SettingsPanel::new(),
            settings_dirty_at: None,
            search: SearchBar::new(),
            show_search: false,
            search_edit: String::new(),
            show_md: false,
            md_path: String::new(),
            md_rx: None,
            md_blocks: None,
            show_ed: false,
            manager: WorkspaceManager::single(),
            ws_tabs_ui: Default::default(),
            ws_sidebar_ui: Default::default(),
            show_ws_sidebar: false,
            #[cfg(not(target_arch = "wasm32"))]
            explorer: Default::default(),
            #[cfg(not(target_arch = "wasm32"))]
            explorer_service: None,
            #[cfg(not(target_arch = "wasm32"))]
            show_explorer: false,
            quick_open: Default::default(),
            show_quick_open: false,
            term_host: None,
            git_endpoint,
            ed_path: String::new(),
            editor: None,
            tabs,
            recovery: Some(recovery),
            recovery_stamp: None,
            recovery_at: std::time::Instant::now(),
            ed_status: String::new(),
            find_replace: FindReplace::default(),
            show_commune: false,
            approvals: None,
            approval_view: None,
            commune: None,
            commune_view: None,
            topology: None,
            topology_view: None,
            dispatch: DispatchState::default(),
            history: None,
            history_view: None,
            kernel_guard: None,
            show_diff: false,
            diff_path: String::new(),
            diff_staged: false,
            diff: None,
            diff_view: None,
            diff_status: String::new(),
        }
    }

    /// Web build: the same shell without the kernel-backed services (their
    /// browser transport lands with the wasm HostLink slice).
    #[cfg(target_arch = "wasm32")]
    pub fn new(link: Box<dyn LinkPort>) -> Self {
        let mut panes = HashMap::new();
        panes.insert(0, PaneSlot::fresh());
        let (store, settings) = shared_settings();
        crate::i18n::set_locale_from_str(&settings.lang);
        Self {
            link,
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
            show_git: false,
            show_search_panel: false,
            show_hosts: false,
            dialog: DialogState::default(),
            toasts: Toasts::default(),
            root: String::new(),
            drag_pane: None,
            mobile_section: crate::mobile::MobileSection::Terminal,
            pane_meta: HashMap::new(),
            editor_cursor: 0,
            sidebar_section: SidebarSection::Files,
            focus_state: None,
            zoom_pane: None,
            last_rects: Vec::new(),
            store,
            settings,
            settings_panel: SettingsPanel::new(),
            settings_dirty_at: None,
            search: SearchBar::new(),
            show_search: false,
            search_edit: String::new(),
            show_md: false,
            md_path: String::new(),
            md_rx: None,
            md_blocks: None,
            show_ed: false,
            manager: WorkspaceManager::single(),
            ws_tabs_ui: Default::default(),
            ws_sidebar_ui: Default::default(),
            show_ws_sidebar: false,
            #[cfg(not(target_arch = "wasm32"))]
            explorer: Default::default(),
            #[cfg(not(target_arch = "wasm32"))]
            explorer_service: None,
            #[cfg(not(target_arch = "wasm32"))]
            show_explorer: false,
            quick_open: Default::default(),
            show_quick_open: false,
            term_host: None,
            ed_path: String::new(),
            tabs: EditorTabs::new(),
            ed_status: String::new(),
            find_replace: FindReplace::default(),
            show_commune: false,
            show_diff: false,
            diff_path: String::new(),
            diff_staged: false,
            diff_status: String::new(),
        }
    }

    fn fresh_id(&mut self) -> CommandId {
        let id = CommandId(self.next_cmd);
        self.next_cmd += 1;
        id
    }

    fn dispatch(&mut self, command: HostCommand) {
        if let Err(error) = self.link.send(command) {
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

    /// Explorer root: the kernel FS root pairing (the user's working
    /// directory in the desktop entry — CHG-168/170).
    #[cfg(not(target_arch = "wasm32"))]
    fn explorer_root(&self) -> String {
        // CHG-200: the resolved workspace root (never the install dir).
        self.root.clone()
    }

    /// Open a file in the editor (shared by explorer and quick open).
    #[cfg(not(target_arch = "wasm32"))]
    fn open_editor_path(&mut self, path: String) {
        // CHG-200: opening a file must reveal the editor panel.
        self.show_ed = true;
        self.ed_path = path;
        if self.editor.is_none() {
            self.editor = Some(EditorService::new(self.git_endpoint.clone()));
        }
        if let Some(editor) = &mut self.editor {
            editor.open(self.ed_path.clone());
        }
    }

    /// Quick-open candidates: everything the explorer tree has loaded
    /// (files only) plus open tabs. The full index walk lands with the
    /// search round.
    fn quick_open_candidates(&self) -> Vec<String> {
        let mut paths: Vec<String> = Vec::new();
        #[cfg(not(target_arch = "wasm32"))]
        for rows in self.explorer.pages.values() {
            for row in rows {
                if !row.is_dir {
                    paths.push(row.path.clone());
                }
            }
        }
        for (path, _) in self.tabs.paths() {
            paths.push(path);
        }
        paths.sort();
        paths.dedup();
        paths
    }

    /// A workspace with no terminal and no pending spawn gets one (CHG-171):
    /// switching or creating a workspace always lands on a live pane.
    fn ensure_workspace_terminal(&mut self) {
        let uid = self.manager.current_uid();
        let has_terminal = self.panes.values().any(|slot| slot.key.is_some());
        let has_pending = self.pending_spawn.iter().any(|(pending, _, _)| *pending == uid);
        if !has_terminal && !has_pending {
            let slot = if self.panes.contains_key(&self.focused) {
                self.focused
            } else {
                0
            };
            self.request_spawn(slot);
        }
    }

    /// Apply one workspace action from the tabs/sidebar views (CHG-169).
    fn apply_workspace_action(&mut self, action: WorkspaceAction) {
        match action {
            WorkspaceAction::Switch(index) => {
                if index != self.manager.active && index < self.manager.entries.len() {
                    let current = WorkspaceStash {
                        layout: std::mem::replace(&mut self.layout, Layout::single()),
                        panes: std::mem::take(&mut self.panes),
                        focused: self.focused,
                    };
                    let incoming = self.manager.switch(index, current);
                    self.layout = incoming.layout;
                    self.panes = incoming.panes;
                    self.focused = incoming.focused;
                    self.ensure_workspace_terminal();
                }
            }
            WorkspaceAction::New => {
                let name = format!("workspace {}", self.manager.entries.len() + 1);
                let index = self.manager.add(name);
                self.apply_workspace_action(WorkspaceAction::Switch(index));
            }
            WorkspaceAction::Rename(index, name) => self.manager.rename(index, name),
            WorkspaceAction::Close(uid) => {
                let Some(index) = self.manager.index_of_uid(uid) else {
                    return;
                };
                let doomed = if index == self.manager.active {
                    let stashed = WorkspaceStash {
                        layout: std::mem::replace(&mut self.layout, Layout::single()),
                        panes: std::mem::take(&mut self.panes),
                        focused: self.focused,
                    };
                    let _ = self.manager.close(index);
                    self.focused = 0;
                    // The new active workspace comes live out of its stash.
                    let fresh = WorkspaceStash {
                        layout: Layout::single(),
                        panes: std::collections::HashMap::from([(0, PaneSlot::fresh())]),
                        focused: 0,
                    };
                    let incoming = self.manager.entries[self.manager.active]
                        .stash
                        .take()
                        .unwrap_or(fresh);
                    self.layout = incoming.layout;
                    self.panes = incoming.panes;
                    self.focused = incoming.focused;
                    self.ensure_workspace_terminal();
                    Some(stashed)
                } else {
                    self.manager.close(index).flatten()
                };
                // Closing a workspace ends its Host sessions explicitly.
                if let Some(stash) = doomed {
                    for (_, slot) in stash.panes {
                        if let Some(key) = slot.key {
                            let id = self.fresh_id();
                            self.dispatch(HostCommand::DestroyPane { id, pane: key });
                        }
                    }
                }
            }
            WorkspaceAction::Reorder(from, to) => self.manager.reorder(from, to),
            WorkspaceAction::Save(index) => {
                if let Some(entry) = self.manager.entries.get_mut(index) {
                    entry.saved = true;
                }
            }
        }
    }

    /// Keep a process-scoped resource (the in-process kernel) alive for the
    /// app's lifetime; dropping it early breaks every pane (CHG-168).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn keep_alive(&mut self, guard: Box<dyn std::any::Any>) {
        self.kernel_guard = Some(guard);
    }

    /// Throttled crash-recovery snapshot (CHG-168): at most every 2 s and
    /// only when the tab state actually changed.
    #[cfg(not(target_arch = "wasm32"))]
    fn maybe_snapshot_recovery(&mut self) {
        if self.recovery_at.elapsed() < std::time::Duration::from_secs(2) {
            return;
        }
        self.recovery_at = std::time::Instant::now();
        if self.tabs.is_empty() {
            return;
        }
        let fingerprint = self.tabs.fingerprint();
        if self.recovery_stamp == Some(fingerprint) {
            return;
        }
        let snapshot = self.tabs.snapshot();
        if let Some(store) = &self.recovery {
            match store.save(&snapshot) {
                Ok(()) => self.recovery_stamp = Some(fingerprint),
                Err(error) => self.last_error = Some(error),
            }
        }
    }

    /// Workspace identity for the Commune surfaces: the focused pane's
    /// workspace once its terminal exists.
    #[cfg(not(target_arch = "wasm32"))]
    fn commune_workspace(&self) -> Option<String> {
        self.panes
            .get(&self.focused)
            .and_then(|slot| slot.key)
            .map(|key| key.workspace.0.to_string())
    }

    /// Push theme + font settings into the live render core (CHG-173):
    /// terminal palette, shared font config and every pane's cell metrics.
    /// The pane grid reflows through the existing grid-follow logic.
    fn apply_settings_to_terminal(&mut self) {
        let (cell_w, cell_h) = self.settings.cell_metrics();
        let theme = self.settings.terminal_theme();
        if let Some(host) = &self.term_host {
            let mut host = host.borrow_mut();
            host.theme = theme.clone();
            host.set_font("Consolas".to_string(), self.settings.term_font_size as f32);
        }
        for slot in self.panes.values_mut() {
            if let Some(view) = &mut slot.view {
                view.set_theme(theme.clone());
                view.set_cell_size(cell_w, cell_h);
            }
        }
    }

    /// Persist settings with a small debounce (slider drags mutate per
    /// frame); flushes immediately once the panel closes.
    fn flush_settings(&mut self) {
        let Some(stamp) = self.settings_dirty_at else {
            return;
        };
        if self.settings_panel.open && stamp.elapsed() < std::time::Duration::from_millis(400) {
            return;
        }
        self.settings_dirty_at = None;
        if let Err(error) = self.store.save(&self.settings) {
            self.last_error = Some(error);
        }
    }

    /// Terminal-frame prelude (CHG-158/178): create the shared host if
    /// needed, follow the region size, open the frame. Shared by the dock
    /// loop and the mobile terminal section.
    fn term_prelude(&mut self, state: Option<&egui_wgpu::RenderState>, area: egui::Rect) {
        if let Some(state) = state {
            if self.term_host.is_none() {
                match TermHost::new(state, area.width(), area.height(), 1.0) {
                    Ok(host) => {
                        // Theme injection at birth (CHG-200): boot with
                        // the configured palette/font, not the default.
                        host.borrow_mut().theme = self.settings.terminal_theme();
                        host.borrow_mut().set_font(
                            "Consolas".to_string(),
                            self.settings.term_font_size as f32,
                        );
                        self.term_host = Some(host);
                    }
                    Err(error) => self.last_error = Some(format!("term host: {error}")),
                }
            }
            if let Some(host) = &self.term_host {
                let mut host = host.borrow_mut();
                let (w, h) = host.size();
                if (w - area.width()).abs() > 1.0 || (h - area.height()).abs() > 1.0 {
                    host.resize(area.width(), area.height());
                }
                host.begin_frame();
            }
        }
    }

    /// One pane's terminal body (CHG-168/171/178): view creation, live
    /// grid-follow with the debounced PTY resize, origin tracking, the
    /// frame-store crop and pointer-gesture routing (CHG-183). Returns the
    /// frame's dispatch plans (PTY resizes + gesture bytes).
    fn draw_pane_body(
        &mut self,
        ui: &mut egui::Ui,
        slot: usize,
        body_rect: egui::Rect,
        area: egui::Rect,
        state: Option<&egui_wgpu::RenderState>,
    ) -> PaneFramePlan {
        let mut plan = PaneFramePlan::default();
        ui.scope_builder(egui::UiBuilder::new().max_rect(body_rect), |ui| {
            let origin = (
                body_rect.min.x - area.min.x,
                body_rect.min.y - area.min.y,
            );
            if let (Some(state), Some(host)) = (state, &self.term_host) {
                let entry = self.panes.entry(slot).or_insert_with(PaneSlot::fresh);
                let (cell_w, cell_h) = self.settings.cell_metrics();
                let grid = desired_grid(
                    body_rect.width(),
                    body_rect.height(),
                    cell_w,
                    cell_h,
                );
                if entry.key.is_some() && entry.view.is_none() {
                    match TermView::with_scrollback(
                        host,
                        grid.0 as usize,
                        grid.1 as usize,
                        cell_w,
                        cell_h,
                        origin,
                        self.settings.scrollback_lines.max(100) as usize,
                    ) {
                        Ok(mut view) => {
                            let pending: Vec<Vec<u8>> = entry.pending.drain(..).collect();
                            for bytes in pending {
                                view.feed(&bytes);
                            }
                            entry.view = Some(view);
                            entry.last_grid = Some(grid);
                        }
                        Err(error) => {
                            self.last_error = Some(format!("term view: {error}"));
                        }
                    }
                }
                if let Some(view) = &mut entry.view {
                    // Follow the allocation live (CHG-168): the view
                    // tracks every change; the PTY resize debounces
                    // to settled geometry (CHG-171) so a drag never
                    // storms ConPTY through destructive tiny grids.
                    if entry.last_grid != Some(grid) {
                        view.resize(grid.0 as usize, grid.1 as usize);
                        entry.last_grid = Some(grid);
                        entry.grid_settled_at = Some(std::time::Instant::now());
                    }
                    if entry.sent_grid != entry.last_grid
                        && entry.grid_settled_at.is_some_and(|at| {
                            at.elapsed() >= std::time::Duration::from_millis(150)
                        })
                    {
                        if let Some(key) = entry.key {
                            plan.resizes.push((key, grid.0, grid.1));
                        }
                        entry.sent_grid = entry.last_grid;
                    }
                    view.set_origin(host, origin.0, origin.1);
                    view.tick();
                    let response = view.show(ui, host, state);
                    // Kernel semantic events (CHG-186): title / cwd / bell.
                    for event in view.drain_kernel_events() {
                        use ridge_term::term::terminal::KernelEvent;
                        let meta = self.pane_meta.entry(slot).or_default();
                        match event {
                            KernelEvent::TitleChanged(title) => meta.title = Some(title),
                            KernelEvent::IconNameChanged(name) => {
                                if meta.title.is_none() {
                                    meta.title = Some(name);
                                }
                            }
                            KernelEvent::CwdChanged(cwd) => {
                                meta.cwd = Some(normalize_cwd(&cwd));
                            }
                            KernelEvent::Bell => {
                                meta.bell_at = Some(std::time::Instant::now());
                            }
                        }
                    }
                    // Pointer gestures (CHG-183): PTY mouse reporting when
                    // the app claims the mouse — else local wheel paging and
                    // drag selection with clipboard copy.
                    let claimed = view.claims_mouse();
                    let pointer_pos = ui
                        .input(|input| input.pointer.hover_pos())
                        .filter(|pos| body_rect.contains(*pos))
                        .map(|pos| (pos.x - body_rect.min.x, pos.y - body_rect.min.y));
                    // File drag & drop (CHG-195): release over the body
                    // pastes the dragged paths into this pane.
                    #[cfg(not(target_arch = "wasm32"))]
                    if let Some(payload) = self.file_drag.clone() {
                        if pointer_pos.is_some()
                            && ui.input(|input| input.pointer.any_released())
                        {
                            let bytes = crate::explorer_ops::paste_bytes(
                                &payload,
                                view.terminal().modes().bracketed_paste,
                            );
                            if let Some(key) = entry.key {
                                plan.stdin.push((key, bytes));
                            }
                            self.file_drag = None;
                        }
                    }
                    if claimed {
                        let snapshot = crate::input::PointerSnapshot {
                            pos: pointer_pos,
                            delta: ui.input(|input| {
                                let d = input.pointer.delta();
                                (d.x, d.y)
                            }),
                            pressed: ui.input(|input| {
                                [
                                    input.pointer.button_pressed(egui::PointerButton::Primary),
                                    input.pointer.button_pressed(egui::PointerButton::Middle),
                                    input.pointer.button_pressed(egui::PointerButton::Secondary),
                                ]
                            }),
                            released: ui.input(|input| {
                                [
                                    input.pointer.button_released(egui::PointerButton::Primary),
                                    input.pointer.button_released(egui::PointerButton::Middle),
                                    input.pointer.button_released(egui::PointerButton::Secondary),
                                ]
                            }),
                            held: ui.input(|input| {
                                if input.pointer.button_down(egui::PointerButton::Primary) {
                                    Some(0)
                                } else if input.pointer.button_down(egui::PointerButton::Middle) {
                                    Some(1)
                                } else if input.pointer.button_down(egui::PointerButton::Secondary) {
                                    Some(2)
                                } else {
                                    None
                                }
                            }),
                            wheel: ui.input(|input| input.smooth_scroll_delta.y),
                            cancelled: ui.input(|input| {
                                input
                                    .events
                                    .iter()
                                    .any(|event| matches!(event, egui::Event::PointerGone))
                            }),
                            shift: ui.input(|input| input.modifiers.shift),
                            ctrl: ui.input(|input| input.modifiers.ctrl),
                            alt: ui.input(|input| input.modifiers.alt),
                        };
                        for gesture in crate::input::report_gestures(&snapshot) {
                            if let Some(bytes) = view.mouse_input(&gesture) {
                                if !bytes.is_empty() {
                                    if let Some(key) = entry.key {
                                        plan.stdin.push((key, bytes));
                                    }
                                }
                            }
                        }
                    } else {
                        if pointer_pos.is_some() {
                            let wheel = ui.input(|input| input.smooth_scroll_delta.y);
                            if wheel.abs() > 0.5 {
                                // Alt-screen wheels speak arrows (CHG-186,
                                // xterm ?1007 semantics); primary screens
                                // page the history.
                                let alt = view.terminal().is_alt_screen();
                                let bytes = crate::input::alt_scroll_bytes(
                                    wheel,
                                    alt,
                                    false,
                                    view.terminal().modes(),
                                );
                                match bytes {
                                    Some(bytes) => {
                                        if let Some(key) = entry.key {
                                            plan.stdin.push((key, bytes));
                                        }
                                    }
                                    None => view.scroll_wheel(-wheel),
                                }
                            }
                        }
                        let local = ui.input(|input| {
                            input
                                .pointer
                                .interact_pos()
                                .map(|pos| (pos.x - body_rect.min.x, pos.y - body_rect.min.y))
                        });
                        // Double/triple click: word / line selection via
                        // the core's Unicode-aware model (CHG-186).
                        if response.double_clicked() {
                            if let Some((x, y)) = local {
                                view.select_word_at_px(x, y);
                            }
                        }
                        if response.triple_clicked() {
                            if let Some((x, y)) = local {
                                view.select_line_at_px(x, y);
                            }
                        }
                        if response.drag_started() {
                            if let Some((x, y)) = local {
                                view.selection_begin(x, y);
                            }
                        }
                        if response.dragged() {
                            if let Some((x, y)) = local {
                                view.selection_drag(x, y);
                            }
                        }
                        if response.drag_stopped() {
                            if let Some(text) = view.selection_finish() {
                                ui.ctx().copy_text(text);
                            }
                        }
                        // Body context menu (CHG-186/189): copy, select
                        // all, clear, cwd copying, splits — with the REAL
                        // keymap shortcuts on the bound items.
                        let mut menu: Vec<BodyAction> = Vec::new();
                        let keymap = self.settings.keymap.clone();
                        response.context_menu(|ui| {
                            if view.selection_text().is_some() {
                                if ui.button(crate::i18n::t("menu.copy")).clicked() {
                                    menu.push(BodyAction::Copy);
                                    ui.close();
                                }
                            }
                            if ui.button(crate::i18n::t("menu.select_all")).clicked() {
                                menu.push(BodyAction::SelectAll);
                                ui.close();
                            }
                            ui.separator();
                            if ui.button(crate::i18n::t("menu.clear")).clicked() {
                                menu.push(BodyAction::Clear);
                                ui.close();
                            }
                            ui.separator();
                            if ui.button(crate::i18n::t("menu.copy_cwd")).clicked() {
                                menu.push(BodyAction::CopyCwd);
                                ui.close();
                            }
                            if ui.button(crate::i18n::t("menu.copy_cwd_rel")).clicked() {
                                menu.push(BodyAction::CopyCwdRel);
                                ui.close();
                            }
                            ui.separator();
                            for (label, action) in [
                                ("menu.split_right", BodyAction::SplitRight),
                                ("menu.split_down", BodyAction::SplitDown),
                                ("menu.close_pane", BodyAction::ClosePane),
                            ] {
                                let shortcut = menu_shortcut(label)
                                    .and_then(|key| keymap.get(key))
                                    .map(String::as_str);
                                if ui
                                    .button(menu_item_label(
                                        crate::i18n::t(label),
                                        shortcut,
                                    ))
                                    .clicked()
                                {
                                    menu.push(action);
                                    ui.close();
                                }
                            }
                        });
                        plan.menu.extend(menu.into_iter().map(|action| (slot, action)));
                    }
                } else {
                    ui.label(crate::i18n::t("app.pane_connecting"));
                }
            } else {
                ui.label(crate::i18n::t("app.render_unavailable"));
            }
        });
        plan
    }

    /// Terminal-frame postlude (CHG-178/183): close the frame, dispatch PTY
    /// resizes and gesture bytes, route keyboard/IME events to the focused
    /// pane.
    fn term_postlude(&mut self, ui: &mut egui::Ui, plan: PaneFramePlan) {
        if let Some(host) = &self.term_host {
            host.borrow_mut().end_frame();
        }
        for (pane, cols, rows) in plan.resizes {
            let id = self.fresh_id();
            self.dispatch(HostCommand::Resize { id, pane, cols, rows });
        }
        for (pane, bytes) in plan.stdin {
            if !bytes.is_empty() {
                let id = self.fresh_id();
                self.dispatch(HostCommand::WriteStdin { id, pane, bytes });
            }
        }
        // Body-menu actions (CHG-186).
        for (slot, action) in plan.menu {
            match action {
                BodyAction::Copy => {
                    let text = self
                        .panes
                        .get(&slot)
                        .and_then(|entry| entry.view.as_ref())
                        .and_then(|view| view.selection_text());
                    if let Some(text) = text {
                        ui.ctx().copy_text(text);
                    }
                }
                BodyAction::SelectAll => {
                    if let Some(entry) = self.panes.get_mut(&slot) {
                        if let Some(view) = &mut entry.view {
                            view.select_all();
                        }
                    }
                }
                BodyAction::Clear => {
                    if let Some(entry) = self.panes.get_mut(&slot) {
                        if let Some(view) = &mut entry.view {
                            view.clear_preserving_prompt();
                        }
                    }
                }
                BodyAction::CopyCwd | BodyAction::CopyCwdRel => {
                    let cwd = self
                        .pane_meta
                        .get(&slot)
                        .and_then(|meta| meta.cwd.clone())
                        .unwrap_or_default();
                    let text = if action == BodyAction::CopyCwdRel {
                        self.cwd_relative(&cwd)
                    } else {
                        cwd
                    };
                    if !text.is_empty() {
                        ui.ctx().copy_text(text);
                    }
                }
                BodyAction::SplitRight => {
                    self.focus(slot);
                    self.split_and_spawn(Axis::Horizontal);
                }
                BodyAction::SplitDown => {
                    self.focus(slot);
                    self.split_and_spawn(Axis::Vertical);
                }
                BodyAction::ClosePane => self.finish_close(slot),
            }
        }
        // Input isolation (CHG-200): while a text edit holds keyboard
        // focus the events belong to the edit, never the PTY.
        let events: Vec<egui::Event> = if ui.ctx().egui_wants_keyboard_input() {
            Vec::new()
        } else {
            ui.ctx().input(|i| i.events.clone())
        };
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
    }

    /// Fold background service outcomes (git / search) into view state.
    #[cfg(not(target_arch = "wasm32"))]
    fn poll_services(&mut self) {
        if let Some(git) = &mut self.git {
            if let Some(snapshot) = git.poll() {
                self.git_snapshot = Some(snapshot);
            }
            // A finished mutation refreshes the repo view (CHG-174).
            if let Some(result) = git.poll_mutation() {
                match result {
                    Ok(()) => {
                        git.refresh();
                        self.toasts.push(
                            ToastKind::Success,
                            crate::i18n::t("toast.done"),
                            crate::dialog_toast::now_ms(),
                        );
                    }
                    Err(error) => {
                        self.toasts.push(
                            ToastKind::Error,
                            error.clone(),
                            crate::dialog_toast::now_ms(),
                        );
                        self.last_error = Some(format!("git: {error}"));
                    }
                }
            }
        }
        if let Some(service) = &mut self.search_service {
            if let Some(outcome) = service.poll() {
                self.search_view.ingest(outcome);
            }
        }
        let cloud_result = self.cloud_service.as_mut().and_then(|s| s.poll());
        if let Some(result) = cloud_result {
            let pending = self.cloud_pending.take();
            match result {
                Ok(value) => {
                    let body = value.as_str().unwrap_or_default().to_string();
                    match pending {
                        Some("login") => match crate::cloud_panel::parse_auth(&body) {
                            Ok((token, account)) => {
                                crate::cloud_panel::save_token(&token);
                                self.cloud_state.token = Some(token);
                                self.cloud_state.account = Some(account);
                                self.cloud_state.status =
                                    Some(crate::i18n::t("cloud.logged_in").to_string());
                                self.cloud_state.password.clear();
                                if let Some(token) = self.cloud_state.token.clone() {
                                    if let Some(service) = &mut self.cloud_service {
                                        service
                                            .call(crate::cloud_panel::devices_request(&token));
                                        self.cloud_pending = Some("devices");
                                    }
                                }
                            }
                            Err(error) => self.cloud_state.status = Some(error),
                        },
                        Some("devices") => {
                            self.cloud_state.devices =
                                crate::cloud_panel::parse_devices(&body);
                        }
                        Some("checkin") => {
                            self.cloud_state.status =
                                Some(crate::i18n::t("cloud.checked_in").to_string());
                        }
                        _ => {}
                    }
                }
                Err(error) => self.cloud_state.status = Some(error),
            }
        }
        if let Some(service) = &mut self.hosts_service {
            if let Some(result) = service.poll() {
                match result {
                    Ok(hosts) => self.hosts = Some(hosts),
                    Err(error) => self.hosts_state.error = Some(error),
                }
            }
            if let Some(result) = service.poll_action() {
                match result {
                    Ok(()) => {
                        service.refresh();
                        self.toasts.push(
                            ToastKind::Success,
                            crate::i18n::t("toast.done"),
                            crate::dialog_toast::now_ms(),
                        );
                    }
                    Err(error) => {
                        self.toasts.push(
                            ToastKind::Error,
                            error.clone(),
                            crate::dialog_toast::now_ms(),
                        );
                        self.hosts_state.error = Some(error);
                    }
                }
            }
        }
    }

    /// Mobile shell (CHG-178): top bar with the compact pane switcher,
    /// one full-screen section, bottom navigation. Single-column
    /// semantics — dock, side panels and split chrome stay hidden.
    fn draw_mobile_shell(
        &mut self,
        ui: &mut egui::Ui,
        state: Option<&egui_wgpu::RenderState>,
    ) {
        #[cfg(not(target_arch = "wasm32"))]
        self.poll_services();

        let mut focus_pane: Option<usize> = None;
        let mut new_terminal = false;
        let mut section = self.mobile_section;
        // Top bar: workspace name + pane chips (the old mobile TopBar).
        egui::Panel::top("mobile_top").show_inside(ui, |ui| {
            ui.set_min_height(crate::mobile::TOUCH_MIN);
            ui.horizontal(|ui| {
                let name = self
                    .manager
                    .entries
                    .get(self.manager.active)
                    .map(|entry| entry.name.clone())
                    .unwrap_or_default();
                ui.label(egui::RichText::new(name).strong());
                ui.separator();
                let slots: Vec<usize> = {
                    let mut slots: Vec<usize> = self.panes.keys().copied().collect();
                    slots.sort_unstable();
                    slots
                };
                for slot in slots {
                    let (chip_rect, chip_response) = ui.allocate_exact_size(
                        egui::vec2(52.0, crate::mobile::TOUCH_MIN),
                        egui::Sense::click(),
                    );
                    if self.focused == slot {
                        ui.painter().rect_filled(
                            chip_rect,
                            crate::ui_kit::RADIUS_SM,
                            ui.visuals().selection.bg_fill.gamma_multiply(0.25),
                        );
                    }
                    crate::ui_kit::paint_ellipsis(
                        ui.painter(),
                        egui::Rect::from_min_size(
                            egui::pos2(chip_rect.min.x + 4.0, chip_rect.min.y + 14.0),
                            egui::vec2(14.0, 14.0),
                        ),
                        ui.visuals().text_color(),
                    );
                    ui.painter().text(
                        egui::pos2(chip_rect.min.x + 24.0, chip_rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        format!("{}", slot + 1),
                        egui::FontId::proportional(crate::ui_kit::TEXT_SM),
                        ui.visuals().text_color(),
                    );
                    if chip_response.clicked() {
                        focus_pane = Some(slot);
                    }
                }
                if ui.button("+").clicked() {
                    new_terminal = true;
                }
            });
        });
        // Bottom navigation (touch-sized).
        egui::Panel::bottom("mobile_nav").show_inside(ui, |ui| {
            ui.set_min_height(crate::mobile::NAV_HEIGHT);
            ui.horizontal(|ui| {
                for nav in crate::mobile::MobileSection::all() {
                    // Icon + label stack (CHG-185).
                    let icon = match nav {
                        crate::mobile::MobileSection::Terminal => crate::ui_kit::Icon::Terminal,
                        crate::mobile::MobileSection::Explorer => crate::ui_kit::Icon::Folder,
                        crate::mobile::MobileSection::Git => crate::ui_kit::Icon::GitBranch,
                        crate::mobile::MobileSection::Search => crate::ui_kit::Icon::Search,
                        crate::mobile::MobileSection::Settings => crate::ui_kit::Icon::Settings,
                    };
                    let (rect, response) = ui.allocate_exact_size(
                        egui::vec2(crate::mobile::NAV_HEIGHT + 16.0, crate::mobile::TOUCH_MIN),
                        egui::Sense::click(),
                    );
                    if response.hovered() {
                        ui.painter().rect_filled(
                            rect,
                            crate::ui_kit::RADIUS_SM,
                            ui.visuals().widgets.hovered.bg_fill,
                        );
                    }
                    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                        ui.vertical_centered(|ui| {
                            ui.add_space(5.0);
                            let (icon_rect, _) = ui.allocate_exact_size(
                                egui::vec2(18.0, 18.0),
                                egui::Sense::hover(),
                            );
                            crate::ui_kit::paint_icon(
                                ui.painter(),
                                icon_rect,
                                icon,
                                ui.visuals().text_color(),
                            );
                            ui.label(
                                egui::RichText::new(crate::i18n::t(nav.nav_key()))
                                    .size(crate::ui_kit::TEXT_XS),
                            );
                        });
                    });
                    if response.clicked() {
                        section = nav;
                    }
                }
            });
        });
        // Settings renders as the modal it already is; snap back to the
        // last real section underneath.
        if section == crate::mobile::MobileSection::Settings {
            self.settings_panel.open = true;
        } else {
            self.mobile_section = section;
        }
        if let Some(slot) = focus_pane {
            self.focus(slot);
        }
        if new_terminal {
            self.split_and_spawn(Axis::Horizontal);
        }

        // Content region.
        egui::CentralPanel::default().show_inside(ui, |ui| {
            match self.mobile_section {
                crate::mobile::MobileSection::Terminal => {
                    let area = ui.max_rect();
                    self.term_prelude(state, area);
                    let plans = self.draw_pane_body(ui, self.focused, area, area, state);
                    self.term_postlude(ui, plans);
                }
                #[cfg(not(target_arch = "wasm32"))]
                crate::mobile::MobileSection::Explorer => {
                    if let Some(service) = &mut self.explorer_service {
                        while let Some((path, append, result)) = service.poll() {
                            match result {
                                Ok(page) => self.explorer.ingest(&path, page, append),
                                Err(error) => self.explorer.error = Some(error),
                            }
                        }
                        if let Some(result) = service.poll_fs() {
                            self.explorer_fs_outcome(result);
                        }
                    }
                    let root = self.explorer_root();
                    let mut actions = Vec::new();
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        actions = crate::explorer::draw(ui, &root, &mut self.explorer);
                    });
                    self.handle_explorer_actions(actions);
                }
                #[cfg(not(target_arch = "wasm32"))]
                crate::mobile::MobileSection::Git => {
                    let actions = egui::ScrollArea::vertical()
                        .show(ui, |ui| {
                            GitService::draw(
                                ui,
                                self.git_snapshot.as_ref(),
                                &mut self.git_panel_state,
                            )
                        })
                        .inner;
                    for action in actions {
                        if let Some(git) = &mut self.git {
                            if !git.mutate(&action) {
                                git.refresh();
                            }
                        }
                    }
                }
                #[cfg(not(target_arch = "wasm32"))]
                crate::mobile::MobileSection::Search => {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        let root = self.explorer_root();
                        let service = self.search_service.as_mut().expect("search service");
                        let opened = crate::search_view::draw(
                            ui,
                            &mut self.search_view,
                            service,
                            &root,
                        );
                        for path in opened {
                            self.open_editor_path(path);
                        }
                    });
                }
                // Settings opens as the modal above; any residual view of
                // the section shows the terminal underneath.
                crate::mobile::MobileSection::Settings => {
                    let area = ui.max_rect();
                    self.term_prelude(state, area);
                    let plans = self.draw_pane_body(ui, self.focused, area, area, state);
                    self.term_postlude(ui, plans);
                }
                #[cfg(target_arch = "wasm32")]
                _ => {
                    ui.label(crate::i18n::t("mobile.section_pending"));
                }
            }
        });

        // Settings modal + debounced persistence (shared with desktop).
        if self.settings_panel.draw(ui.ctx(), &mut self.settings) {
            self.settings_dirty_at = Some(std::time::Instant::now());
            self.apply_settings_to_terminal();
        }
        self.flush_settings();
    }

    /// A drag released outside a pane cancels it (CHG-195).
    #[cfg(not(target_arch = "wasm32"))]
    fn clear_dead_drags(&mut self, ui: &egui::Ui) {
        if self.file_drag.is_some() && ui.input(|input| input.pointer.any_released()) {
            self.file_drag = None;
        }
    }

    /// Mark the workspace serving  unread (CHG-197).
    #[cfg(not(target_arch = "wasm32"))]
    fn mark_workspace_unread(&mut self, workspace_id: &str) {
        let index = self.manager.entries.iter().position(|entry| {
            entry.stash.as_ref().map_or(false, |stash| {
                stash.panes.values().any(|pane| {
                    pane.key.map_or(false, |key| {
                        key.workspace.0.to_string() == workspace_id
                    })
                })
            })
        });
        if let Some(index) = index {
            self.manager.mark_unread(index);
        }
    }

    /// Copy-relative path of a pane cwd (CHG-189): root-relative on
    /// desktop, basename where no root exists (the web build).
    fn cwd_relative(&self, cwd: &str) -> String {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let root = self.explorer_root();
            if let Some(rel) = cwd.strip_prefix(&root) {
                return rel.trim_start_matches(['/', '\\']).to_string();
            }
        }
        cwd.rsplit_once(['/', '\\'])
            .map(|(_, name)| name.to_string())
            .unwrap_or_else(|| cwd.to_string())
    }

    /// Open the sidebar on `section` (CHG-187): expands when collapsed,
    /// triggers the section's refresh hooks.
    fn open_sidebar(&mut self, section: SidebarSection) {
        self.sidebar_section = section;
        self.settings.sidebar_collapsed = false;
        self.settings_dirty_at = Some(std::time::Instant::now());
        #[cfg(not(target_arch = "wasm32"))]
        match section {
            SidebarSection::Git => {
                if let Some(git) = &mut self.git {
                    git.refresh();
                }
            }
            SidebarSection::Hosts => {
                if let Some(service) = &mut self.hosts_service {
                    service.refresh();
                }
            }
            SidebarSection::Agents => {
                if self.commune.is_none() {
                    self.commune = Some(crate::commune_panel::CommuneService::new(
                        self.git_endpoint.clone(),
                    ));
                }
                if let Some(service) = &mut self.commune {
                    service.refresh();
                }
                if self.topology.is_none() {
                    self.topology = Some(TopologyService::new(
                        self.git_endpoint.clone(),
                        self.commune_workspace(),
                    ));
                }
                if let Some(service) = &mut self.topology {
                    service.refresh();
                }
                if self.history.is_none() {
                    if let Some(workspace) = self.commune_workspace() {
                        self.history = Some(HistoryService::new(
                            self.git_endpoint.clone(),
                            workspace,
                        ));
                    }
                }
                if let Some(service) = &mut self.history {
                    service.refresh();
                }
            }
            _ => {}
        }
    }

    /// Sidebar body (CHG-187): the section currently selected by the
    /// activity rail. Sections keep their state across switches (the old
    /// lazy-mount + hidden semantics).
    fn draw_sidebar_body(&mut self, ui: &mut egui::Ui) {
        match self.sidebar_section {
            SidebarSection::Files => {
                for action in crate::workspace_sidebar::draw(
                    ui,
                    &self.manager,
                    &mut self.ws_sidebar_ui,
                ) {
                    self.apply_workspace_action(action);
                }
                ui.separator();
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let root = self.explorer_root();
                    let mut actions = Vec::new();
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        actions = crate::explorer::draw(ui, &root, &mut self.explorer);
                    });
                    self.handle_explorer_actions(actions);
                }
            }
            SidebarSection::Search => {
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let root = self.explorer_root();
                    let service = self.search_service.as_mut().expect("search service");
                    let opened =
                        crate::search_view::draw(ui, &mut self.search_view, service, &root);
                    for path in opened {
                        self.open_editor_path(path);
                    }
                }
            }
            SidebarSection::Git => {
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let actions = GitService::draw(
                        ui,
                        self.git_snapshot.as_ref(),
                        &mut self.git_panel_state,
                    );
                    for action in actions {
                        // Destructive ops confirm first (CHG-194).
                        let destructive = matches!(
                            action,
                            GitAction::Discard(_)
                                | GitAction::CleanUntracked(_)
                                | GitAction::Reset { .. }
                                | GitAction::StashDrop(_)
                                | GitAction::Revert(_)
                        );
                        if destructive {
                            let label = crate::git_panel::destructive_label(&action);
                            self.pending_git_action = Some(action);
                            self.dialog.confirm(crate::i18n::t_fmt(
                                "git.confirm_fmt",
                                &[("action", label)],
                            ));
                        } else if let Some(git) = &mut self.git {
                            if !git.mutate(&action) {
                                git.refresh();
                            }
                        }
                    }
                }
            }
            SidebarSection::Agents => {
                #[cfg(not(target_arch = "wasm32"))]
                self.draw_agents_section(ui);
            }
            SidebarSection::Hosts => {
                #[cfg(not(target_arch = "wasm32"))]
                {
                    // ridge-cloud account + devices (CHG-202).
                    if self.cloud_state.token.is_some()
                        && self.cloud_state.devices.is_empty()
                        && self.cloud_pending.is_none()
                    {
                        self.cloud_pending = Some("devices");
                        if let Some(token) = self.cloud_state.token.clone() {
                            if let Some(service) = &mut self.cloud_service {
                                service.call(crate::cloud_panel::devices_request(&token));
                            }
                        }
                    }
                    for action in crate::cloud_panel::draw(ui, &mut self.cloud_state) {
                        match action {
                            crate::cloud_panel::CloudAction::Login { email, password } => {
                                if let Some(service) = &mut self.cloud_service {
                                    service.call(crate::cloud_panel::login_request(
                                        &email, &password,
                                    ));
                                    self.cloud_pending = Some("login");
                                }
                            }
                            crate::cloud_panel::CloudAction::Logout => {
                                crate::cloud_panel::clear_token();
                                self.cloud_state = Default::default();
                            }
                            crate::cloud_panel::CloudAction::Checkin => {
                                if let Some(token) = self.cloud_state.token.clone() {
                                    if let Some(service) = &mut self.cloud_service {
                                        service.call(crate::cloud_panel::checkin_request(&token));
                                        self.cloud_pending = Some("checkin");
                                    }
                                }
                            }
                            crate::cloud_panel::CloudAction::RefreshDevices => {
                                if let Some(token) = self.cloud_state.token.clone() {
                                    if let Some(service) = &mut self.cloud_service {
                                        service.call(crate::cloud_panel::devices_request(&token));
                                        self.cloud_pending = Some("devices");
                                    }
                                }
                            }
                            crate::cloud_panel::CloudAction::AddDevice { id, name } => {
                                if let Some(service) = &mut self.hosts_service {
                                    service.act(&HostsAction::Upsert {
                                        label: name,
                                        addr: format!("{id}.9527127.xyz"),
                                        id: id.clone(),
                                        rdg: false,
                                    });
                                }
                            }
                        }
                    }
                    let actions =
                        crate::hosts_panel::draw(ui, self.hosts.as_ref(), &mut self.hosts_state);
                    for action in actions {
                        match action {
                            HostsAction::Remove(id) => {
                                self.pending_host_remove = Some(id.clone());
                                self.dialog.confirm(crate::i18n::t_fmt(
                                    "hosts.remove_confirm_fmt",
                                    &[("name", &id)],
                                ));
                            }
                            HostsAction::Attach { host_id, session_id } => {
                                self.dock_pick = Some((host_id, session_id));
                            }
                            other => {
                                if let Some(service) = &mut self.hosts_service {
                                    if !service.act(&other) {
                                        service.refresh();
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// The Agents section (the old Agent's Commune): roster, topology,
    /// history and the HITL approval desk.
    #[cfg(not(target_arch = "wasm32"))]
    fn draw_agents_section(&mut self, ui: &mut egui::Ui) {
        if let Some(service) = &mut self.commune {
            while let Some(result) = service.poll() {
                match result {
                    Ok(view) => self.commune_view = Some(view),
                    Err(error) => self.ed_status = error,
                }
            }
        }
        if ui.button(crate::i18n::t("common.refresh")).clicked() {
            if let Some(service) = &mut self.commune {
                service.refresh();
            }
            if let Some(service) = &mut self.approvals {
                service.refresh();
            }
            if let Some(service) = &mut self.topology {
                service.refresh();
            }
            if let Some(service) = &mut self.history {
                service.refresh();
            }
        }
        commune_panel::draw(ui, self.commune_view.as_ref());
        ui.separator();
        if self.topology.is_none() {
            self.topology = Some(TopologyService::new(
                self.git_endpoint.clone(),
                self.commune_workspace(),
            ));
        }
        if let Some(service) = &mut self.topology {
            while let Some(view) = service.poll() {
                self.topology_view = Some(view);
            }
        }
        crate::commune_topology::draw(
            ui,
            &self.git_endpoint,
            self.topology_view.as_ref(),
            &mut self.dispatch,
        );
        ui.separator();
        if self.history.is_none() {
            if let Some(workspace) = self.commune_workspace() {
                self.history = Some(HistoryService::new(self.git_endpoint.clone(), workspace));
            }
        }
        if let Some(service) = &mut self.history {
            while let Some(view) = service.poll() {
                self.history_view = Some(view);
            }
        }
        // Unread badges (CHG-197): history growth while the user is
        // elsewhere marks the owning workspace tab (the old
        // communeUnreadWorkspaces semantics).
        let count = self
            .history_view
            .as_ref()
            .map(|view| crate::commune_history::history_count(&view.document))
            .unwrap_or(0);
        if count > self.commune_history_seen {
            let grew = self.commune_history_seen > 0;
            self.commune_history_seen = count;
            if grew && self.sidebar_section != SidebarSection::Agents {
                let ws_id = self
                    .history
                    .as_ref()
                    .map(|service| service.workspace_id().to_string());
                if let Some(ws_id) = ws_id {
                    self.mark_workspace_unread(&ws_id);
                }
            }
        }
        crate::commune_history::draw(ui, self.history_view.as_ref());
        ui.separator();
        if self.approvals.is_none() {
            self.approvals = Some(ApprovalService::new(self.git_endpoint.clone()));
        }
        if let Some(service) = &mut self.approvals {
            while let Some(result) = service.poll() {
                match result {
                    Ok(view) => self.approval_view = Some(view),
                    Err(error) => self.ed_status = error,
                }
            }
        }
        let mut toggle_hitl = false;
        let mut dismiss: Option<String> = None;
        commune_panel::draw_approval(
            ui,
            self.approval_view.as_ref(),
            &mut toggle_hitl,
            &mut dismiss,
        );
        if toggle_hitl {
            let enabled = self
                .approval_view
                .as_ref()
                .and_then(|view| view.hitl_enabled)
                .unwrap_or(false);
            if let Some(service) = &mut self.approvals {
                service.set_hitl(!enabled);
            }
        }
        if let Some(id) = dismiss {
            if let Some(service) = &mut self.approvals {
                service.dismiss_rejection(id);
            }
        }
    }

    /// A finished file operation refreshes the tree and reports (CHG-188).
    #[cfg(not(target_arch = "wasm32"))]
    fn explorer_fs_outcome(&mut self, result: Result<(), String>) {
        match result {
            Ok(()) => {
                self.toasts.push(
                    ToastKind::Success,
                    crate::i18n::t("toast.done"),
                    crate::dialog_toast::now_ms(),
                );
                let root = self.explorer_root();
                if let Some(service) = &mut self.explorer_service {
                    service.fetch(crate::explorer::FetchRequest {
                        path: root,
                        offset: 0,
                        limit: crate::explorer::ExplorerState::PAGE,
                    });
                }
            }
            Err(error) => {
                self.toasts.push(
                    ToastKind::Error,
                    error,
                    crate::dialog_toast::now_ms(),
                );
            }
        }
    }

    /// Explorer intents (CHG-188): open files, fetch pages, run file
    /// operations, scope search, confirm deletions.
    #[cfg(not(target_arch = "wasm32"))]
    fn handle_explorer_actions(&mut self, actions: Vec<crate::explorer::ExplorerAction>) {
        for action in actions {
            match action {
                crate::explorer::ExplorerAction::Open(path) => self.open_editor_path(path),
                crate::explorer::ExplorerAction::Fetch(request) => {
                    if let Some(service) = &mut self.explorer_service {
                        service.fetch(request);
                    }
                }
                crate::explorer::ExplorerAction::Fs(fs_action) => {
                    if let Some(service) = &mut self.explorer_service {
                        service.act(&fs_action);
                    }
                }
                crate::explorer::ExplorerAction::Drag(payload) => {
                    self.file_drag = Some(payload);
                }
                crate::explorer::ExplorerAction::ConfirmDelete(path) => {
                    self.pending_explorer_delete = Some(path.clone());
                    self.dialog.confirm(crate::i18n::t_fmt(
                        "explorer.delete_confirm_fmt",
                        &[("name", &path)],
                    ));
                }
                crate::explorer::ExplorerAction::SearchInFolder(rel) => {
                    self.open_sidebar(SidebarSection::Search);
                    self.search_view.include = format!("{rel}/**");
                }
            }
        }
    }

    /// Focus protocol (CHG-183): `?1004` sequences on pane/window focus
    /// transitions — out to the losing pane, in to the gaining one.
    fn sync_focus_events(&mut self, window_focused: bool) {
        let target = self.focused;
        let mut sends: Vec<(usize, bool)> = Vec::new();
        match self.focus_state {
            Some((pane, true)) => {
                if !window_focused || pane != target {
                    sends.push((pane, false));
                }
                if window_focused && pane != target {
                    sends.push((target, true));
                }
            }
            Some((pane, false)) => {
                if window_focused {
                    sends.push((target, true));
                }
            }
            None => {
                if window_focused {
                    sends.push((target, true));
                }
            }
        }
        self.focus_state = Some((target, window_focused));
        for (slot, focused) in sends {
            let message = self.panes.get(&slot).and_then(|entry| {
                let key = entry.key?;
                let bytes = entry.view.as_ref()?.focus_seq(focused)?;
                Some((key, bytes))
            });
            if let Some((pane, bytes)) = message {
                let id = self.fresh_id();
                self.dispatch(HostCommand::WriteStdin { id, pane, bytes });
            }
        }
    }

    fn request_spawn(&mut self, slot: usize) {
        let id = self.fresh_id();
        // The spawn cwd must live inside the kernel's FS root (the user's
        // working directory in the desktop entry) or the sandbox rejects
        // the terminal as outside the permitted roots (CHG-168). The
        // settings default cwd wins when it is absolute and inside the
        // root (CHG-173).
        let current = std::env::current_dir()
            .unwrap_or_else(|_| std::env::temp_dir())
            .display()
            .to_string();
        let cwd = self.settings.spawn_cwd(&current, &current);
        let workspace = WorkspaceId::new();
        self.dispatch(HostCommand::SpawnTerminal {
            id,
            workspace,
            pane: PaneId::new(),
            entry: "dashboard".into(),
            cwd,
        });
        self.pending_spawn
            .push_back((self.manager.current_uid(), slot, workspace));
    }

    fn split_and_spawn(&mut self, axis: Axis) -> Option<usize> {
        if let Some(slot) = self.layout.split(self.focused, axis) {
            self.panes.insert(slot, PaneSlot::fresh());
            self.focus(slot);
            self.request_spawn(slot);
            Some(slot)
        } else {
            None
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
                let (cell_w, cell_h) = self.settings.cell_metrics();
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
        self.link.pump();
        for event in self.link.drain_events() {
            self.events_seen += 1;
            match event {
                HostEvent::Connected { runtime_epoch } => {
                    self.status = format!("connected (epoch {runtime_epoch})");
                    self.runtime_epoch = Some(runtime_epoch.to_string());
                    self.request_spawn(0);
                }
                HostEvent::PaneReady { pane, cols, rows } => {
                    self.status = format!("pane ready {cols}x{rows}");
                    if let Some(position) = self
                        .pending_spawn
                        .iter()
                        .position(|(_, _, workspace)| *workspace == pane.workspace)
                    {
                        let (uid, slot, _) =
                            self.pending_spawn.remove(position).expect("position held");
                        if uid == self.manager.current_uid() {
                            if let Some(entry) = self.panes.get_mut(&slot) {
                                entry.key = Some(pane);
                            }
                        } else if let Some(index) = self.manager.index_of_uid(uid) {
                            // Route home across the switch (CHG-171).
                            let entry = &mut self.manager.entries[index];
                            let stash = entry.stash.get_or_insert_with(|| WorkspaceStash {
                                layout: Layout::single(),
                                panes: std::collections::HashMap::new(),
                                focused: 0,
                            });
                            stash
                                .panes
                                .entry(slot)
                                .or_insert_with(PaneSlot::fresh)
                                .key = Some(pane);
                        } else {
                            // The workspace closed mid-creation: end the
                            // orphan session explicitly.
                            let id = self.fresh_id();
                            self.dispatch(HostCommand::DestroyPane { id, pane });
                        }
                    }
                }
                HostEvent::Output { pane, bytes } => {
                    self.output_bytes += bytes.len() as u64;
                    let text = String::from_utf8_lossy(&bytes);
                    self.push_recent(&text);
                    let mut delivered = false;
                    for entry in self.panes.values_mut() {
                        if entry.key == Some(pane) {
                            if let Some(view) = &mut entry.view {
                                view.feed(&bytes);
                            } else if entry.pending.len() < 64 {
                                entry.pending.push_back(bytes.clone());
                            }
                            delivered = true;
                            break;
                        }
                    }
                    if !delivered {
                        // Background workspaces keep streaming into their
                        // stash (CHG-171): output is never dropped.
                        for entry in self.manager.entries.iter_mut() {
                            if let Some(stash) = &mut entry.stash {
                                for slot in stash.panes.values_mut() {
                                    if slot.key == Some(pane) {
                                        if slot.pending.len() < 64 {
                                            slot.pending.push_back(bytes.clone());
                                        }
                                        break;
                                    }
                                }
                            }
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

/// The workspace root (CHG-200): the configured default cwd when it is
/// absolute and exists, else the desktop working directory.
pub fn resolve_fs_root(default_cwd: &str, current_dir: &str) -> String {
    let configured = default_cwd.trim();
    if !configured.is_empty() {
        let path = std::path::Path::new(configured);
        if path.is_absolute() && path.exists() {
            return configured.to_string();
        }
    }
    current_dir.to_string()
}

/// Load the persisted settings (boot seam, CHG-200).
pub fn load_settings() -> Settings {
    shared_settings().1
}

pub fn settings_dir() -> std::path::PathBuf {
    std::env::var("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir())
        .join("ridge-gui")
}

fn shared_settings() -> (SettingsStore, Settings) {
    let store = SettingsStore::new(settings_dir().join("settings.json"));
    let settings = store.load();
    (store, settings)
}

impl eframe::App for RidgeApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        #[cfg(not(target_arch = "wasm32"))]
        self.maybe_snapshot_recovery();
        self.drain_events();
        // Focus protocol (CHG-183): ?1004 sequences on focus transitions.
        let window_focused = ui.ctx().input(|input| input.focused);
        self.sync_focus_events(window_focused);
        // Theme chrome follows the persisted choice (dark / light / custom,
        // CHG-173), and the shell runs on the tauri-era rhythm (CHG-184).
        ui.ctx().set_visuals(self.settings.visuals());
        crate::ui_kit::apply_style(ui.ctx());
        // Configurable hotkeys (settings keymap).
        let actions: [&str; 5] = [
            "split_horizontal",
            "split_vertical",
            "close_pane",
            "toggle_git",
            "toggle_search",
        ];
        for action in actions {
            if let Some(label) = self.settings.keymap.get(action).cloned() {
                if let Some((modifiers, key)) = parse_hotkey(&label) {
                    if ui.input_mut(|input| input.consume_key(modifiers, key)) {
                        match action {
                            "split_horizontal" => { self.split_and_spawn(Axis::Horizontal); }
                            "split_vertical" => { self.split_and_spawn(Axis::Vertical); }
                            "close_pane" => self.close_focused(),
                            "toggle_git" => self.open_sidebar(SidebarSection::Git),
                            "toggle_search" => self.open_sidebar(SidebarSection::Search),
                            _ => {}
                        }
                    }
                }
            }
        }
        // Pane keyboard traversal (CHG-183): Ctrl+Shift+arrows move focus
        // to the geometric neighbor.
        for (key, dir) in [
            (egui::Key::ArrowLeft, crate::workspace::NavDir::Left),
            (egui::Key::ArrowRight, crate::workspace::NavDir::Right),
            (egui::Key::ArrowUp, crate::workspace::NavDir::Up),
            (egui::Key::ArrowDown, crate::workspace::NavDir::Down),
        ] {
            if ui.input_mut(|input| {
                input.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, key)
            }) {
                if let Some(next) = crate::workspace::neighbor(&self.last_rects, self.focused, dir) {
                    self.focus(next);
                }
            }
        }
        // Sidebar + find-bar hotkeys (CHG-187): Ctrl+B toggles the
        // sidebar; Ctrl+F toggles the in-terminal find bar.
        if ui.input_mut(|input| input.consume_key(egui::Modifiers::CTRL, egui::Key::B)) {
            self.settings.sidebar_collapsed = !self.settings.sidebar_collapsed;
            self.settings_dirty_at = Some(std::time::Instant::now());
        }
        if ui.input_mut(|input| input.consume_key(egui::Modifiers::CTRL, egui::Key::F)) {
            self.show_search = !self.show_search;
        }
        // Terminal host-priority hotkeys (CHG-186/189): explicit copy,
        // Windows copy-on-Ctrl+C (selection wins; otherwise the
        // interrupt flows to the PTY), palette, history paging, rescue.
        if ui.input_mut(|input| {
            input.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::C)
        }) {
            let text = self
                .panes
                .get(&self.focused)
                .and_then(|entry| entry.view.as_ref())
                .and_then(|view| view.selection_text());
            if let Some(text) = text {
                ui.ctx().copy_text(text);
            }
        }
        {
            let text = self
                .panes
                .get(&self.focused)
                .and_then(|entry| entry.view.as_ref())
                .and_then(|view| view.selection_text());
            if text.is_some()
                && ui
                    .input_mut(|input| input.consume_key(egui::Modifiers::CTRL, egui::Key::C))
            {
                if let Some(text) = text {
                    ui.ctx().copy_text(text);
                }
            }
        }
        for (modifiers, key) in [
            (egui::Modifiers::CTRL, egui::Key::P),
            (egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::P),
        ] {
            if ui.input_mut(|input| input.consume_key(modifiers, key)) {
                self.show_quick_open = !self.show_quick_open;
                if self.show_quick_open {
                    let candidates = self.quick_open_candidates();
                    self.quick_open.open_with(candidates);
                }
            }
        }
        if ui.input_mut(|input| {
            input.consume_key(egui::Modifiers::SHIFT, egui::Key::PageDown)
        }) {
            if let Some(entry) = self.panes.get_mut(&self.focused) {
                if let Some(view) = &mut entry.view {
                    let page = view.terminal().rows() as f32;
                    view.scroll_wheel(-page);
                }
            }
        }
        if ui.input_mut(|input| {
            input.consume_key(egui::Modifiers::SHIFT, egui::Key::PageUp)
        }) {
            if let Some(entry) = self.panes.get_mut(&self.focused) {
                if let Some(view) = &mut entry.view {
                    let page = view.terminal().rows() as f32;
                    view.scroll_wheel(page);
                }
            }
        }
        if ui.input_mut(|input| {
            input.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::R)
        }) {
            if let Some(entry) = self.panes.get_mut(&self.focused) {
                if let Some(view) = &mut entry.view {
                    view.reset_input_modes();
                }
            }
            self.toasts.push(
                ToastKind::Info,
                crate::i18n::t("term.modes_reset"),
                crate::dialog_toast::now_ms(),
            );
        }
        let state = frame.wgpu_render_state();

        // Dialogs + toasts (CHG-180) float above both shells.
        self.dialog.draw(ui.ctx());
        self.toasts.draw(ui.ctx(), crate::dialog_toast::now_ms());
        #[cfg(not(target_arch = "wasm32"))]
        if !self.dialog.open() {
            if let Some(answer) = self.dialog.result.take() {
                if let Some(id) = self.pending_host_remove.take() {
                    if answer {
                        if let Some(service) = &mut self.hosts_service {
                            if !service.act(&HostsAction::Remove(id)) {
                                service.refresh();
                            }
                        }
                    }
                }
                if let Some(path) = self.pending_explorer_delete.take() {
                    if answer {
                        if let Some(service) = &mut self.explorer_service {
                            service.act(&crate::explorer::FsAction::Delete { path });
                        }
                    }
                }
                if let Some(action) = self.pending_git_action.take() {
                    if answer {
                        if let Some(git) = &mut self.git {
                            if !git.mutate(&action) {
                                git.refresh();
                            }
                        }
                    }
                }
            }
        }

        // Dock region picker (CHG-196): the attach flow's second step.
        #[cfg(not(target_arch = "wasm32"))]
        if self.dock_pick.is_some() {
            crate::ui_kit::dim_backdrop(ui.ctx(), egui::Id::new("dock-pick-backdrop"));
            let mut outcome = None;
            egui::Window::new(crate::i18n::t("hosts.dock_pick"))
                .id(egui::Id::new("dock-pick"))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ui.ctx(), |ui| {
                    outcome = crate::hosts_panel::draw_dock_picker(ui);
                });
            match outcome {
                Some(Ok(region)) => {
                    let (host_id, session_id) = self.dock_pick.take().expect("pick pending");
                    if let Some(service) = &mut self.hosts_service {
                        service.act(&HostsAction::Attach { host_id, session_id });
                    }
                    // The attached pane docks at the picked region with
                    // the move_pane geometry.
                    let prev = self.focused;
                    let axis = crate::hosts_panel::region_axis(region);
                    if let Some(slot) = self.split_and_spawn(axis) {
                        self.layout.move_pane(slot, prev, crate::hosts_panel::region_zone(region));
                        self.focus(slot);
                    }
                }
                Some(Err(())) => self.dock_pick = None,
                None => {}
            }
        }

        // Responsive shell (CHG-178): phone widths get the mobile layout
        // (bottom nav + single column); desktop keeps the dock.
        if crate::mobile::layout_mode(ui.max_rect().width())
            == crate::mobile::LayoutMode::Mobile
        {
            self.draw_mobile_shell(ui, state);
            return;
        }

        // Workspace chrome (CHG-169/172): the custom headless titlebar
        // hosts the workspace tab strip and the window controls.
        let mut ws_actions: Vec<WorkspaceAction> = Vec::new();
        let mut window_actions: Vec<crate::titlebar::WindowAction> = Vec::new();
        // Header (CHG-187): one row — title/window controls, workspace
        // tabs, then the old header action cluster (split / quick open /
        // overlays).
        egui::Panel::top("titlebar").show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                window_actions.extend(crate::titlebar::draw(ui, "Ridge"));
                ws_actions.extend(crate::workspace_tabs::draw(
                    ui,
                    &self.manager,
                    &mut self.ws_tabs_ui,
                ));
                if crate::ui_kit::icon_button(
                    ui,
                    crate::ui_kit::Icon::SplitRight,
                    crate::i18n::t("app.split_right"),
                )
                .clicked()
                {
                    self.split_and_spawn(Axis::Horizontal);
                }
                if crate::ui_kit::icon_button(
                    ui,
                    crate::ui_kit::Icon::SplitDown,
                    crate::i18n::t("app.split_down"),
                )
                .clicked()
                {
                    self.split_and_spawn(Axis::Vertical);
                }
                if crate::ui_kit::icon_button(
                    ui,
                    crate::ui_kit::Icon::Search,
                    crate::i18n::t("quick.title"),
                )
                .clicked()
                {
                    self.show_quick_open = !self.show_quick_open;
                    if self.show_quick_open {
                        let candidates = self.quick_open_candidates();
                        self.quick_open.open_with(candidates);
                    }
                }
                if crate::ui_kit::icon_button(ui, crate::ui_kit::Icon::Doc, crate::i18n::t("app.md"))
                    .clicked()
                {
                    self.show_md = !self.show_md;
                }
                if crate::ui_kit::icon_button(ui, crate::ui_kit::Icon::Edit, crate::i18n::t("app.ed"))
                    .clicked()
                {
                    self.show_ed = !self.show_ed;
                }
                if crate::ui_kit::icon_button(ui, crate::ui_kit::Icon::Diff, crate::i18n::t("app.diff"))
                    .clicked()
                {
                    self.show_diff = !self.show_diff;
                }
            });
        });
        for action in window_actions {
            crate::titlebar::apply_window_action(ui.ctx(), action);
        }
        for action in ws_actions {
            self.apply_workspace_action(action);
        }
        // Quick open (CHG-170): Ctrl/Cmd+P, the tauri-era default.
        let quick_open_hotkey = ui
            .input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::P));
        if quick_open_hotkey {
            self.show_quick_open = !self.show_quick_open;
            if self.show_quick_open {
                let candidates = self.quick_open_candidates();
                self.quick_open.open_with(candidates);
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            // Explorer service pump (one-shot background fetches).
            if self.explorer_service.is_none() {
                self.explorer_service = Some(crate::explorer::ExplorerService::new(
                    self.git_endpoint.clone(),
                ));
            }
            if let Some(service) = &mut self.explorer_service {
                while let Some((path, append, result)) = service.poll() {
                    match result {
                        Ok(page) => self.explorer.ingest(&path, page, append),
                        Err(error) => self.explorer.error = Some(error),
                    }
                }
                if let Some(result) = service.poll_fs() {
                    self.explorer_fs_outcome(result);
                }
            }
            // Activity rail (CHG-187): the old 52px icon nav.
            egui::Panel::left("activity_rail")
                .resizable(false)
                .default_size(52.0)
                .show_inside(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(8.0);
                        for section in SidebarSection::all() {
                            let selected = self.sidebar_section == section;
                            if crate::ui_kit::rail_button(
                                ui,
                                section.icon(),
                                crate::i18n::t(section.nav_key()),
                                selected,
                            )
                            .clicked()
                            {
                                if self.settings.sidebar_collapsed
                                    || self.sidebar_section != section
                                {
                                    self.open_sidebar(section);
                                } else {
                                    self.settings.sidebar_collapsed = true;
                                    self.settings_dirty_at = Some(std::time::Instant::now());
                                }
                            }
                            ui.add_space(6.0);
                        }
                        ui.with_layout(
                            egui::Layout::bottom_up(egui::Align::Center),
                            |ui| {
                                ui.add_space(10.0);
                                if crate::ui_kit::rail_button(
                                    ui,
                                    crate::ui_kit::Icon::Settings,
                                    crate::i18n::t("app.settings"),
                                    false,
                                )
                                .clicked()
                                {
                                    self.settings_panel.open = true;
                                }
                            },
                        );
                    });
                });
            // Sidebar (CHG-187): resizable container with persisted width
            // and collapse; a narrow drag collapses it (old grip rule).
            if !self.settings.sidebar_collapsed {
                let viewport_w = ui.max_rect().width();
                let width =
                    clamp_sidebar_width(self.settings.sidebar_width as f32, viewport_w);
                let width_before = self.settings.sidebar_width;
                let inner = egui::Panel::left("sidebar")
                    .resizable(true)
                    .default_size(width)
                    .size_range(20.0..=clamp_sidebar_width(2000.0, viewport_w))
                    .show_inside(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                self.draw_sidebar_body(ui);
                            });
                    });
                // Sidebar context menu (CHG-189): switch sections.
                let mut sidebar_nav: Option<SidebarSection> = None;
                inner.response.context_menu(|ui| {
                    for section in SidebarSection::all() {
                        if ui.button(crate::i18n::t(section.nav_key())).clicked() {
                            sidebar_nav = Some(section);
                            ui.close();
                        }
                    }
                });
                if let Some(section) = sidebar_nav {
                    self.open_sidebar(section);
                }
                let dragged_w = inner.response.rect.width();
                if collapses_at(dragged_w) {
                    self.settings.sidebar_collapsed = true;
                    self.settings_dirty_at = Some(std::time::Instant::now());
                } else {
                    let clamped = clamp_sidebar_width(dragged_w, viewport_w) as u16;
                    if clamped != width_before {
                        self.settings.sidebar_width = clamped;
                        self.settings_dirty_at = Some(std::time::Instant::now());
                    }
                }
            }
        }
        if self.show_quick_open {
            if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                self.show_quick_open = false;
            } else if let Some(path) = crate::quick_open::draw(ui, &mut self.quick_open) {
                self.show_quick_open = false;
                let _ = path;
                #[cfg(not(target_arch = "wasm32"))]
                self.open_editor_path(path);
            }
        }
        // Status strip (CHG-187): the diagnostic line lives at the
        // window foot (honest deviation — the old shell had no status
        // bar; pane headers carry the product chrome).
        egui::Panel::bottom("status_strip").show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(&self.status).size(crate::ui_kit::TEXT_XS).weak());
            });
        });
        if self.show_search {
            egui::Panel::top("search_bar").show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::t("editor.find"));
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
                    if ui.button(crate::i18n::t("app.prev")).clicked() {
                        self.search_step(false);
                    }
                    if ui.button(crate::i18n::t("app.next")).clicked() {
                        self.search_step(true);
                    }
                    ui.label(crate::i18n::t_fmt(
                        "search.matches_fmt",
                        &[("count", &self.search.match_count().to_string())],
                    ));
                });
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.poll_services();
        }

        if self.show_md {
            egui::Panel::right("md_panel").show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::t("app.file"));
                    ui.text_edit_singleline(&mut self.md_path);
                    if ui.button(crate::i18n::t("app.load")).clicked() {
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
                    ui.label(crate::i18n::t("app.file"));
                    ui.text_edit_singleline(&mut self.ed_path);
                    #[cfg(not(target_arch = "wasm32"))]
                    if ui.button(crate::i18n::t("app.open")).clicked() {
                        if self.editor.is_none() {
                            self.editor = Some(EditorService::new(self.git_endpoint.clone()));
                        }
                        if let Some(editor) = &mut self.editor {
                            editor.open(self.ed_path.clone());
                        }
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    {
                        let dirty = self
                            .tabs
                            .active_tab()
                            .map(|tab| tab.dirty)
                            .unwrap_or(false);
                        let save = ui.add_enabled(
                            self.tabs.active_tab().is_some() && dirty,
                            eframe::egui::Button::new("save"),
                        );
                        if save.clicked() {
                            if let (Some(editor), Some(tab)) =
                                (&mut self.editor, self.tabs.active_tab_mut())
                            {
                                editor.save(
                                    tab.doc.path.clone(),
                                    tab.doc.content.clone(),
                                    tab.doc.base_sha.clone(),
                                );
                            }
                        }
                    }
                    if ui.button(crate::i18n::t("app.diff_active")).clicked() {
                        if let Some(path) = self.tabs.active_path() {
                            self.diff_path = path.to_string();
                            self.show_diff = true;
                        }
                    }
                });
                // Tab bar: one entry per open document, dirty state visible.
                ui.horizontal_wrapped(|ui| {
                    for (index, (path, dirty)) in self.tabs.paths().into_iter().enumerate() {
                        let name = std::path::Path::new(&path)
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or(path.clone());
                        let label = if dirty { format!("{name} •") } else { name };
                        let selected = self.tabs.active_index() == index;
                        if ui.selectable_label(selected, label).clicked() {
                            self.tabs.switch(index);
                        }
                    }
                    if crate::ui_kit::icon_button_sized(
                        ui,
                        crate::ui_kit::Icon::Close,
                        crate::i18n::t("menu.close"),
                        16.0,
                    )
                    .clicked()
                    {
                        self.tabs.close(self.tabs.active_index());
                    }
                });
                ui.label(&self.ed_status);
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(editor) = &mut self.editor {
                    while let Some(reply) = editor.poll() {
                        match reply {
                            EditorReply::Opened(doc) => {
                                if doc.is_binary {
                                    self.ed_status =
                                        format!("{} is binary — not editable", doc.path);
                                } else {
                                    self.ed_status = format!("opened {}", doc.path);
                                    self.tabs.open(doc);
                                }
                            }
                            EditorReply::Saved { path } => {
                                self.ed_status = format!("saved {path}");
                                if let Some(tab) = self.tabs.active_tab_mut() {
                                    tab.dirty = false;
                                    tab.doc.base_sha =
                                        editor::sha256_hex(&tab.doc.content.clone());
                                }
                            }
                            EditorReply::Failed { error } => {
                                self.ed_status = error;
                            }
                        }
                    }
                }
                if let Some(tab) = self.tabs.active_tab_mut() {
                    if editor::draw_find_replace(ui, &mut self.find_replace) {
                        let (text, count) = editor::replace_all(
                            &tab.doc.content,
                            &self.find_replace.find,
                            &self.find_replace.replace,
                            self.find_replace.case_sensitive,
                        );
                        tab.doc.content = text;
                        tab.dirty = tab.dirty || count > 0;
                        self.ed_status = format!("replaced {count} occurrences");
                    }
                    let mut body_changed = false;
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        let response = editor::draw_editor_body_sized(
                            ui,
                            &mut tab.doc,
                            self.settings.editor_font_size as f32,
                            &mut self.editor_cursor,
                        );
                        body_changed = response.changed();
                    });
                    if body_changed {
                        if let Some(tab) = self.tabs.active_tab_mut() {
                            tab.dirty = true;
                        }
                    }
                }
            });
        }
        // Diff panel (kernel-backed fetch): native-only for now.
        #[cfg(not(target_arch = "wasm32"))]
        if self.show_diff {
            egui::Panel::right("diff_panel").show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::t("app.file"));
                    ui.text_edit_singleline(&mut self.diff_path);
                    if ui.selectable_label(self.diff_staged, "staged").clicked() {
                        self.diff_staged = !self.diff_staged;
                    }
                    if ui.button(crate::i18n::t("app.fetch")).clicked() {
                        if self.diff.is_none() {
                            self.diff = Some(DiffService::new(self.git_endpoint.clone()));
                        }
                        if let Some(service) = &mut self.diff {
                            let repo = std::env::temp_dir().display().to_string();
                            service.fetch(repo, self.diff_path.clone(), self.diff_staged);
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

            if self.zoom_pane.is_none() {
                if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                    if let Some((path, _rect)) = self.layout.splitter_at(split_rect, pos.x, pos.y)
                    {
                        // Splitter context menu (CHG-189).
                        if ui.input(|i| i.pointer.secondary_clicked()) {
                            let spot = egui::Rect::from_center_size(pos, egui::vec2(28.0, 28.0));
                            ui.interact(spot, ui.id().with("splitter-menu"), egui::Sense::click())
                                .context_menu(|ui| {
                                    if ui.button(crate::i18n::t("menu.split_right")).clicked() {
                                        self.split_and_spawn(Axis::Horizontal);
                                        ui.close();
                                    }
                                    if ui.button(crate::i18n::t("menu.split_down")).clicked() {
                                        self.split_and_spawn(Axis::Vertical);
                                        ui.close();
                                    }
                                });
                        }
                        if ui.input(|i| i.pointer.primary_down()) {
                            self.layout.drag_splitter(&path, split_rect, pos.x, pos.y);
                        }
                    }
                }
            }

            // Zoom (CHG-183) renders the zoomed pane alone; otherwise the
            // full split tree.
            let rects = match self.zoom_pane {
                Some(zoomed) => vec![(zoomed, split_rect)],
                None => self.layout.rects(split_rect),
            };
            self.last_rects = rects.clone();
            // Shared presentation host: one GpuContext + one frame store for
            // the whole workspace area (CHG-158). One begin/end per frame.
            self.term_prelude(state, area);
            let mut frame_plan = PaneFramePlan::default();
            // Overlays float above the terminal images (CHG-201): collect
            // here, paint after the pane loop.
            let mut focus_rect: Option<egui::Rect> = None;
            let mut drop_rect: Option<egui::Rect> = None;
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
                    focus_rect = Some(egui_rect);
                }
                // Dock drag & drop (CHG-177): highlight the drop zone
                // under the pointer; release re-layouts the split tree.
                let pointer = ui.input(|input| input.pointer.hover_pos());
                if let (Some(from), Some(pointer)) = (self.drag_pane, pointer) {
                    if from != slot && egui_rect.contains(pointer) {
                        let zone = crate::workspace::zone_for(rect, pointer.x, pointer.y);
                        let band = crate::workspace::zone_band(rect, zone);
                        drop_rect = Some(egui::Rect::from_min_max(
                            egui::pos2(band.x, band.y),
                            egui::pos2(band.x + band.w, band.y + band.h),
                        ));
                        if ui.input(|input| input.pointer.any_released()) {
                            if self.layout.move_pane(from, slot, zone) {
                                self.drag_pane = None;
                            }
                        }
                    }
                }
                // Pane header chrome (CHG-169): the tauri-era strip —
                // title row plus the close action.
                let header_h = 24.0_f32.min(egui_rect.height());
                let header_rect = egui::Rect::from_min_max(
                    egui_rect.min,
                    egui::pos2(egui_rect.max.x, egui_rect.min.y + header_h),
                );
                let body_rect = egui::Rect::from_min_max(
                    egui::pos2(egui_rect.min.x, egui_rect.min.y + header_h),
                    egui_rect.max,
                );
                ui.painter().rect_filled(header_rect, 0.0, ui.visuals().faint_bg_color);
                let mut close_pane = false;
                let mut header_menu: Option<crate::titlebar::PaneMenuAction> = None;
                let mut open_scm = false;
                let mut copy_cwd: Option<bool> = None;
                ui.scope_builder(egui::UiBuilder::new().max_rect(header_rect), |ui| {
                    ui.horizontal(|ui| {
                        // Kernel-driven title strip (CHG-186): bell flash
                        // dot, colored proc · cwd from the theme keys.
                        let meta = self.pane_meta.get(&slot).cloned().unwrap_or_default();
                        let bell_hot = meta
                            .bell_at
                            .is_some_and(|at| at.elapsed() < std::time::Duration::from_millis(350));
                        let dot_color = if bell_hot {
                            egui::Color32::WHITE
                        } else {
                            ui.visuals().selection.bg_fill.gamma_multiply(0.9)
                        };
                        let (dot_rect, _) =
                            ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                        crate::ui_kit::paint_dot(ui.painter(), dot_rect.center(), 3.0, dot_color);
                        let (proc_color, sep_color, cwd_color) = title_colors_of(&self.settings);
                        let workspace_title = self
                            .manager
                            .entries
                            .get(self.manager.active)
                            .map(|entry| entry.name.clone())
                            .unwrap_or_default();
                        let proc_name = meta
                            .title
                            .clone()
                            .unwrap_or_else(|| workspace_title.clone());
                        // Header-wide grab (CHG-200): the whole strip
                        // drags the pane — buttons/labels consume their
                        // own clicks first (the titlebar pattern).
                        let grab = ui.interact(
                            header_rect,
                            ui.id().with(("pane-grab", slot)),
                            egui::Sense::click_and_drag(),
                        );
                        if grab.drag_started() {
                            self.drag_pane = Some(slot);
                        }
                        let response = ui.add(
                            egui::Label::new(
                                egui::RichText::new(&proc_name)
                                    .size(crate::ui_kit::TEXT_SM)
                                    .color(proc_color),
                            )
                            .sense(egui::Sense::click()),
                        );
                        if let Some(cwd) = &meta.cwd {
                            ui.label(
                                egui::RichText::new(" · ")
                                    .size(crate::ui_kit::TEXT_SM)
                                    .color(sep_color),
                            );
                            ui.label(
                                egui::RichText::new(cwd)
                                    .size(crate::ui_kit::TEXT_SM)
                                    .color(cwd_color),
                            );
                        }
                        // Working-tree chip (CHG-200): the old diff-pill
                        // tag rides the header again.
                        #[cfg(not(target_arch = "wasm32"))]
                        if let Some(snapshot) = &self.git_snapshot {
                            if let Some(status) = &snapshot.status {
                                if status.is_git_repo {
                                    let files = status.staged.len()
                                        + status.changes.len()
                                        + status.untracked.len();
                                    if files > 0 {
                                        crate::ui_kit::pill(
                                            ui,
                                            &format!("±{files}"),
                                            ui.visuals().selection.bg_fill,
                                        );
                                    }
                                }
                            }
                        }
                        // Pane zoom (CHG-183): double-click toggles the
                        // single-pane view.
                        if response.double_clicked() {
                            self.zoom_pane = if self.zoom_pane == Some(slot) {
                                None
                            } else {
                                Some(slot)
                            };
                        }
                        // Pane git pill (CHG-177): branch + diff summary
                        // with a checkout dropdown.
                        #[cfg(not(target_arch = "wasm32"))]
                        if let Some(snapshot) = &self.git_snapshot {
                            if let Some(status) = &snapshot.status {
                                if status.is_git_repo {
                                    let branch =
                                        status.current_branch.as_deref().unwrap_or("(detached)");
                                    let label = crate::pane_pills::pill_label(
                                        branch,
                                        snapshot.diff_summary.as_ref(),
                                    );
                                    let actions = crate::pane_pills::draw_git_pill(
                                        ui,
                                        &label,
                                        snapshot.branches.as_ref(),
                                        branch,
                                    );
                                    for action in actions {
                                        match action {
                                            crate::pane_pills::PillAction::OpenScm => {
                                                open_scm = true;
                                            }
                                            crate::pane_pills::PillAction::Refresh => {
                                                if let Some(git) = &mut self.git {
                                                    git.refresh();
                                                }
                                            }
                                            crate::pane_pills::PillAction::Checkout(name) => {
                                                if let Some(git) = &mut self.git {
                                                    git.mutate(&GitAction::Checkout(name));
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        // The tauri-era pane chrome menu (CHG-172/189).
                        response.context_menu(|ui| {
                            let keymap = self.settings.keymap.clone();
                            for (label, action) in crate::titlebar::pane_menu_items() {
                                let shortcut = menu_shortcut(label)
                                    .and_then(|key| keymap.get(key))
                                    .map(String::as_str);
                                if ui
                                    .button(menu_item_label(
                                        crate::i18n::t(label),
                                        shortcut,
                                    ))
                                    .clicked()
                                {
                                    header_menu = Some(*action);
                                    ui.close();
                                }
                            }
                            ui.separator();
                            if ui.button(crate::i18n::t("menu.copy_cwd")).clicked() {
                                copy_cwd = Some(false);
                                ui.close();
                            }
                            if ui.button(crate::i18n::t("menu.copy_cwd_rel")).clicked() {
                                copy_cwd = Some(true);
                                ui.close();
                            }
                        });
                        ui.with_layout(
                            eframe::egui::Layout::right_to_left(eframe::egui::Align::Center),
                            |ui| {
                                close_pane = crate::ui_kit::icon_button_sized(
                                    ui,
                                    crate::ui_kit::Icon::Close,
                                    crate::i18n::t("menu.close_pane"),
                                    18.0,
                                )
                                .clicked();
                            },
                        );
                    });
                });
                if close_pane {
                    self.finish_close(slot);
                }
                if open_scm {
                    self.open_sidebar(SidebarSection::Git);
                }
                if let Some(relative) = copy_cwd {
                    let cwd = self
                        .pane_meta
                        .get(&slot)
                        .and_then(|meta| meta.cwd.clone())
                        .unwrap_or_default();
                    let text = if relative {
                        self.cwd_relative(&cwd)
                    } else {
                        cwd
                    };
                    if !text.is_empty() {
                        ui.ctx().copy_text(text);
                    }
                }
                match header_menu {
                    Some(crate::titlebar::PaneMenuAction::SplitRight) => {
                        self.focus(slot);
                        self.split_and_spawn(Axis::Horizontal);
                    }
                    Some(crate::titlebar::PaneMenuAction::SplitDown) => {
                        self.focus(slot);
                        self.split_and_spawn(Axis::Vertical);
                    }
                    Some(crate::titlebar::PaneMenuAction::ClosePane) => self.finish_close(slot),
                    None => {}
                }
                // Terminal body (CHG-178: shared with the mobile shell).
                let pane_plan = self.draw_pane_body(ui, slot, body_rect, area, state);
                frame_plan.resizes.extend(pane_plan.resizes);
                frame_plan.stdin.extend(pane_plan.stdin);
                frame_plan.menu.extend(pane_plan.menu);
                // Splitter bands (CHG-201): real drag widgets on each
                // pane's inner edges — nested splits resize reliably.
                if self.zoom_pane.is_none() {
                    let half = crate::workspace::SPLITTER * 0.5;
                    let v_band = egui::Rect::from_min_max(
                        egui::pos2(egui_rect.max.x - half, egui_rect.min.y),
                        egui::pos2(egui_rect.max.x + half, egui_rect.max.y),
                    );
                    let v_resp = ui.interact(
                        v_band,
                        ui.id().with(("split-x", slot)),
                        egui::Sense::drag(),
                    );
                    let h_band = egui::Rect::from_min_max(
                        egui::pos2(egui_rect.min.x, egui_rect.max.y - half),
                        egui::pos2(egui_rect.max.x, egui_rect.max.y + half),
                    );
                    let h_resp = ui.interact(
                        h_band,
                        ui.id().with(("split-y", slot)),
                        egui::Sense::drag(),
                    );
                    for resp in [v_resp, h_resp] {
                        if resp.dragged() {
                            if let Some(pos) = ui.input(|i| i.pointer.hover_pos()) {
                                if let Some((path, _)) =
                                    self.layout.splitter_at(split_rect, pos.x, pos.y)
                                {
                                    self.layout.drag_splitter(&path, split_rect, pos.x, pos.y);
                                }
                            }
                        }
                        if resp.secondary_clicked() {
                            if let Some(pos) = ui.input(|i| i.pointer.hover_pos()) {
                                if self.layout.splitter_at(split_rect, pos.x, pos.y).is_some() {
                                    let spot = egui::Rect::from_center_size(
                                        pos,
                                        egui::vec2(28.0, 28.0),
                                    );
                                    ui.interact(
                                        spot,
                                        ui.id().with(("splitter-menu", slot)),
                                        egui::Sense::click(),
                                    )
                                    .context_menu(|ui| {
                                        if ui.button(crate::i18n::t("menu.split_right")).clicked() {
                                            self.split_and_spawn(Axis::Horizontal);
                                            ui.close();
                                        }
                                        if ui.button(crate::i18n::t("menu.split_down")).clicked() {
                                            self.split_and_spawn(Axis::Vertical);
                                            ui.close();
                                        }
                                    });
                                }
                            }
                        }
                    }
                }
            }
            // Float the chrome above the terminal images (CHG-201).
            if let Some(rect) = focus_rect {
                ui.painter().rect_stroke(
                    rect,
                    0.0,
                    egui::Stroke::new(1.0, ui.visuals().selection.bg_fill),
                    egui::StrokeKind::Inside,
                );
            }
            if let Some(rect) = drop_rect {
                ui.painter().rect_filled(
                    rect,
                    4.0,
                    ui.visuals().selection.bg_fill.gamma_multiply(0.35),
                );
            }

            self.term_postlude(ui, frame_plan);
        });

        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(200));
        #[cfg(not(target_arch = "wasm32"))]
        self.clear_dead_drags(ui);
    }

    fn on_exit(&mut self) {
        // Clean exit clears the crash-recovery snapshot (CHG-168); a crash
        // never reaches this hook and keeps the last snapshot. Settings
        // flush immediately (CHG-173) — a debounced edit must not die with
        // the window.
        self.settings_dirty_at = Some(std::time::Instant::now());
        self.flush_settings();
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(store) = &self.recovery {
            let _ = store.clear();
        }
    }
}
