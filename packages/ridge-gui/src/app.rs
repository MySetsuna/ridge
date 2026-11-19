//! The egui application shell over the shared Host link.

use eframe::egui;
use ridge_client::ids::{CommandId, PaneId, PaneKey, WorkspaceId};
use ridge_client::{HostCommand, HostEvent, HostLink};
use std::collections::VecDeque;

const RECENT_LINES: usize = 200;
const DRAIN_BUDGET: usize = 128;

pub struct RidgeApp {
    link: Option<HostLink>,
    next_cmd: u64,
    status: String,
    runtime_epoch: Option<String>,
    pane: Option<PaneKey>,
    output_bytes: u64,
    events_seen: u64,
    recent: VecDeque<String>,
    recent_bytes: usize,
    last_error: Option<String>,
    spawned: bool,
}

impl RidgeApp {
    pub fn new(link: HostLink) -> Self {
        Self {
            link: Some(link),
            next_cmd: 1,
            status: "connecting".into(),
            runtime_epoch: None,
            pane: None,
            output_bytes: 0,
            events_seen: 0,
            recent: VecDeque::new(),
            recent_bytes: 0,
            last_error: None,
            spawned: false,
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

    /// Single writer: bounded drain once per frame, no repeated side effects
    /// across egui's passes.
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
                }
                HostEvent::PaneReady { pane, cols, rows } => {
                    self.pane = Some(pane);
                    self.status = format!("pane ready {cols}x{rows}");
                    self.spawned = true;
                }
                HostEvent::Output { bytes, .. } => {
                    self.output_bytes += bytes.len() as u64;
                    let text = String::from_utf8_lossy(&bytes);
                    self.push_recent(&text);
                }
                HostEvent::Lagged { .. } => {
                    self.status = "output lagged — snapshot resync required".into();
                }
                HostEvent::PaneClosed { pane } => {
                    self.status = format!("pane closed {pane}");
                }
                HostEvent::CommandFinished { ok, error, .. } => {
                    if !ok {
                        self.last_error = error.or(Some("command failed".into()));
                    }
                }
                HostEvent::Fault { context, error } => {
                    self.last_error = Some(format!("{context}: {error}"));
                }
                HostEvent::Detached { reason } => {
                    self.status = format!("detached ({reason})");
                }
            }
        }
    }

    fn draw(&mut self, ui: &mut egui::Ui) {
        ui.heading("Ridge · egui skeleton (CHG-142)");
        ui.separator();
        egui::Grid::new("host_status").num_columns(2).show(ui, |ui| {
            ui.label("status");
            ui.label(&self.status);
            ui.end_row();
            ui.label("runtime epoch");
            ui.label(self.runtime_epoch.as_deref().unwrap_or("—"));
            ui.end_row();
            ui.label("pane");
            ui.label(
                self.pane
                    .map(|pane| pane.to_string())
                    .unwrap_or_else(|| "—".into()),
            );
            ui.end_row();
            ui.label("events seen");
            ui.label(self.events_seen.to_string());
            ui.end_row();
            ui.label("output bytes");
            ui.label(self.output_bytes.to_string());
            ui.end_row();
        });
        ui.separator();
        ui.horizontal(|ui| {
            let spawn = ui.add_enabled(
                self.runtime_epoch.is_some() && !self.spawned,
                egui::Button::new("spawn demo pane"),
            );
            if spawn.clicked() {
                let id = self.fresh_id();
                let workspace = WorkspaceId::new();
                let pane = PaneId::new();
                self.dispatch(HostCommand::SpawnTerminal {
                    id,
                    workspace,
                    pane,
                    entry: "dashboard".into(),
                    cwd: std::env::temp_dir().display().to_string(),
                });
            }
            let marker = ui.add_enabled(self.spawned, egui::Button::new("send marker"));
            if marker.clicked() {
                let id = self.fresh_id();
                let pane = self.pane.expect("pane set once spawned");
                self.dispatch(HostCommand::WriteStdin {
                    id,
                    pane,
                    bytes: ridge_client::host_link::marker_command().to_vec(),
                });
            }
            let detach = ui.add_enabled(self.spawned, egui::Button::new("detach"));
            if detach.clicked() {
                let id = self.fresh_id();
                self.dispatch(HostCommand::Detach { id });
            }
        });
        if let Some(error) = &self.last_error {
            ui.colored_label(egui::Color32::LIGHT_RED, format!("last error: {error}"));
        }
        ui.separator();
        ui.label("recent output (bounded ring — not a terminal)");
        egui::ScrollArea::vertical()
            .max_height(240.0)
            .stick_to_bottom(true)
            .show(ui, |ui| {
                for line in &self.recent {
                    ui.monospace(line);
                }
            });
        ui.separator();
        ui.small(
            "Terminal rasterization, scrollback and IME arrive with the \
             ridge-term vertical loop; this skeleton proves the Host link \
             and shows live Host state only.",
        );
    }
}

impl eframe::App for RidgeApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.drain_events();
        self.draw(ui);
        // Bounded polling instead of a busy repaint loop.
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(200));
    }
}
