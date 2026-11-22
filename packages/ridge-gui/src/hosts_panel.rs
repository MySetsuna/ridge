//! Multi-host registry panel (CHG-179): the tauri-era HostsPanel +
//! HostConnectDialog core over the kernel's remote-host registry —
//! list hosts (label / kind / addr / status badge / detail / sessions),
//! attach and detach sessions, upsert a host (the connect form) and
//! remove one. Reads ride `read_domain_remote_hosts`; writes go through
//! the typed `/v1/domain/remote-hosts` routes off-thread with a
//! completion signal the app turns into a refresh. Credentials and
//! transport adapters stay kernel-owned — never through the UI.

use std::sync::mpsc::{channel, Receiver};

use eframe::egui;
use serde_json::{json, Value};

use ridge_core::remote::{HostKind, HostRecord, HostStatus};
use ridge_kernel::client;
use ridge_kernel::registry::KernelEndpoint;

use crate::i18n::t;

/// The registry view state (the connect form).
#[derive(Default)]
pub struct HostsPanelState {
    pub form_id: String,
    pub form_label: String,
    pub form_addr: String,
    pub form_rdg: bool,
    pub error: Option<String>,
}

/// User intents from the hosts panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostsAction {
    Attach {
        host_id: String,
        session_id: String,
    },
    Detach {
        host_id: String,
        session_id: String,
    },
    Upsert {
        id: String,
        label: String,
        addr: String,
        rdg: bool,
    },
    Remove(String),
    Refresh,
}

/// The full `HostRecord` upsert body (pure builder): a fresh registration
/// starts disconnected with no sessions; the kernel owns the rest.
pub fn upsert_body(id: &str, label: &str, addr: &str, rdg: bool) -> Value {
    json!({
        "id": id,
        "kind": if rdg { "rdg" } else { "remote" },
        "label": label,
        "addr": addr,
        "status": "disconnected",
        "detail": "",
        "sessions": [],
    })
}

/// The remove route: `DELETE /v1/domain/remote-hosts/{id}`.
pub fn remove_path(id: &str) -> String {
    format!("/v1/domain/remote-hosts/{id}")
}

/// The status badge label key (four states).
pub fn status_key(status: HostStatus) -> &'static str {
    match status {
        HostStatus::Connecting => "hosts.status_connecting",
        HostStatus::Connected => "hosts.status_connected",
        HostStatus::Disconnected => "hosts.status_disconnected",
        HostStatus::Error => "hosts.status_error",
    }
}

/// The kind badge text.
pub fn kind_label(kind: HostKind) -> &'static str {
    match kind {
        HostKind::Remote => "remote",
        HostKind::Rdg => "rdg",
    }
}

pub struct HostsService {
    endpoint: KernelEndpoint,
    rx: Option<Receiver<Result<Vec<HostRecord>, String>>>,
    action_rx: Option<Receiver<Result<(), String>>>,
}

impl HostsService {
    pub fn new(endpoint: KernelEndpoint) -> Self {
        Self {
            endpoint,
            rx: None,
            action_rx: None,
        }
    }

    /// Background registry read.
    pub fn refresh(&mut self) {
        let endpoint = self.endpoint.clone();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let result = client::read_domain_remote_hosts(&endpoint)
                .map(|snapshot| snapshot.hosts)
                .map_err(|error| error.to_string());
            let _ = tx.send(result);
        });
    }

    /// Fire a write off-thread. Returns false for `Refresh`.
    pub fn act(&mut self, action: &HostsAction) -> bool {
        let endpoint = self.endpoint.clone();
        let (tx, rx) = channel();
        self.action_rx = Some(rx);
        let job: Option<Box<dyn FnOnce() -> Result<(), String> + Send>> = match action {
            HostsAction::Attach { host_id, session_id } => {
                let (host_id, session_id) = (host_id.clone(), session_id.clone());
                Some(Box::new(move || {
                    client::attach_domain_remote_host_session(&endpoint, &host_id, &session_id)
                        .map(|_| ())
                        .map_err(|error| error.to_string())
                }))
            }
            HostsAction::Detach { host_id, session_id } => {
                let (host_id, session_id) = (host_id.clone(), session_id.clone());
                Some(Box::new(move || {
                    client::detach_domain_remote_host_session(&endpoint, &host_id, &session_id)
                        .map(|_| ())
                        .map_err(|error| error.to_string())
                }))
            }
            HostsAction::Upsert { id, label, addr, rdg } => {
                let body = upsert_body(id, label, addr, *rdg);
                Some(Box::new(move || {
                    let reply = client::request_json(
                        &endpoint,
                        "POST",
                        "/v1/domain/remote-hosts",
                        Some(&body),
                    )
                    .map_err(|error| error.to_string())?;
                    ok_reply(&reply)
                }))
            }
            HostsAction::Remove(id) => {
                let path = remove_path(id);
                Some(Box::new(move || {
                    let reply = client::request_json(&endpoint, "DELETE", &path, None)
                        .map_err(|error| error.to_string())?;
                    ok_reply(&reply)
                }))
            }
            HostsAction::Refresh => None,
        };
        let Some(job) = job else {
            return false;
        };
        std::thread::spawn(move || {
            let _ = tx.send(job());
        });
        true
    }

    pub fn poll(&mut self) -> Option<Result<Vec<HostRecord>, String>> {
        let mut latest = None;
        if let Some(rx) = &self.rx {
            while let Ok(result) = rx.try_recv() {
                latest = Some(result);
            }
        }
        latest
    }

    pub fn poll_action(&mut self) -> Option<Result<(), String>> {
        let mut latest = None;
        if let Some(rx) = &self.action_rx {
            while let Ok(result) = rx.try_recv() {
                latest = Some(result);
            }
        }
        latest
    }
}

/// The `{ok: …}` reply contract shared by the host routes.
fn ok_reply(reply: &Value) -> Result<(), String> {
    if reply.get("ok").and_then(Value::as_bool) == Some(true) {
        Ok(())
    } else {
        let message = reply
            .pointer("/error/message")
            .and_then(Value::as_str)
            .or_else(|| reply.get("error").and_then(Value::as_str))
            .unwrap_or("host mutation failed");
        Err(message.to_string())
    }
}

/// Draw the panel body; returns the intents the user triggered.
pub fn draw(
    ui: &mut egui::Ui,
    hosts: Option<&Vec<HostRecord>>,
    state: &mut HostsPanelState,
) -> Vec<HostsAction> {
    let mut actions = Vec::new();
    ui.heading(t("hosts.title"));
    if ui.small_button(t("common.refresh")).clicked() {
        actions.push(HostsAction::Refresh);
    }
    // Connect form (the old HostConnectDialog core).
    ui.separator();
    ui.label(t("hosts.add"));
    ui.horizontal(|ui| {
        ui.label(t("hosts.field_id"));
        ui.add(
            egui::TextEdit::singleline(&mut state.form_id)
                .desired_width(110.0)
                .hint_text("host-1"),
        );
        ui.label(t("hosts.field_label"));
        ui.add(
            egui::TextEdit::singleline(&mut state.form_label)
                .desired_width(110.0)
                .hint_text("office"),
        );
    });
    ui.horizontal(|ui| {
        ui.label(t("hosts.field_addr"));
        ui.add(
            egui::TextEdit::singleline(&mut state.form_addr)
                .desired_width(200.0)
                .hint_text("192.168.1.10:7717"),
        );
        ui.checkbox(&mut state.form_rdg, t("hosts.kind_rdg"));
        let can_add = !state.form_id.trim().is_empty() && !state.form_addr.trim().is_empty();
        if ui
            .add_enabled(can_add, egui::Button::new(t("hosts.connect")))
            .clicked()
        {
            actions.push(HostsAction::Upsert {
                id: state.form_id.trim().to_string(),
                label: state.form_label.trim().to_string(),
                addr: state.form_addr.trim().to_string(),
                rdg: state.form_rdg,
            });
            state.form_id.clear();
            state.form_label.clear();
            state.form_addr.clear();
        }
    });
    if let Some(error) = &state.error {
        ui.colored_label(egui::Color32::LIGHT_RED, error.clone());
    }
    ui.separator();
    let Some(hosts) = hosts else {
        ui.label(t("common.loading"));
        return actions;
    };
    if hosts.is_empty() {
        ui.label(t("hosts.no_hosts"));
    }
    for host in hosts {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(&host.label).strong());
            ui.label(
                egui::RichText::new(format!("({})", kind_label(host.kind)))
                    .weak()
                    .size(10.0),
            );
            ui.monospace(&host.addr);
            let status_color = match host.status {
                HostStatus::Connected => egui::Color32::from_rgb(0x36, 0xc2, 0x6e),
                HostStatus::Connecting => egui::Color32::from_rgb(0xfb, 0xbf, 0x24),
                HostStatus::Disconnected => ui.visuals().widgets.noninteractive.fg_stroke.color,
                HostStatus::Error => egui::Color32::LIGHT_RED,
            };
            ui.colored_label(status_color, t(status_key(host.status)));
            if ui.small_button(t("hosts.remove")).clicked() {
                actions.push(HostsAction::Remove(host.id.clone()));
            }
        });
        if !host.detail.is_empty() {
            ui.label(egui::RichText::new(&host.detail).weak().size(10.0));
        }
        for session in &host.sessions {
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                ui.label(&session.title);
                let (label, action) = if session.attached {
                    (
                        t("hosts.detach"),
                        HostsAction::Detach {
                            host_id: host.id.clone(),
                            session_id: session.id.clone(),
                        },
                    )
                } else {
                    (
                        t("hosts.attach"),
                        HostsAction::Attach {
                            host_id: host.id.clone(),
                            session_id: session.id.clone(),
                        },
                    )
                };
                if ui.small_button(label).clicked() {
                    actions.push(action);
                }
            });
        }
        ui.add_space(6.0);
    }
    actions
}

// ── Dock region picker (CHG-196) ──────────────────────────────────────

/// The dock directions an attached session can land in (the old
/// DockRegionPicker).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DockRegion {
    Left,
    Right,
    Top,
    Bottom,
}

/// The picker's regions in display order with their i18n keys.
pub fn dock_regions() -> [(DockRegion, &'static str); 4] {
    [
        (DockRegion::Left, "hosts.dock_left"),
        (DockRegion::Right, "hosts.dock_right"),
        (DockRegion::Top, "hosts.dock_top"),
        (DockRegion::Bottom, "hosts.dock_bottom"),
    ]
}

/// The dock-drop zone a region maps to (the move_pane geometry).
pub fn region_zone(region: DockRegion) -> crate::workspace::DropZone {
    match region {
        DockRegion::Left => crate::workspace::DropZone::Left,
        DockRegion::Right => crate::workspace::DropZone::Right,
        DockRegion::Top => crate::workspace::DropZone::Top,
        DockRegion::Bottom => crate::workspace::DropZone::Bottom,
    }
}

/// The split axis a region implies (left/right split horizontally).
pub fn region_axis(region: DockRegion) -> crate::workspace::Axis {
    match region {
        DockRegion::Left | DockRegion::Right => crate::workspace::Axis::Horizontal,
        DockRegion::Top | DockRegion::Bottom => crate::workspace::Axis::Vertical,
    }
}

/// Draw the region picker; returns the chosen region or `false` cancels
/// (None = still open).
pub fn draw_dock_picker(ui: &mut egui::Ui) -> Option<Result<DockRegion, ()>> {
    let mut outcome = None;
    ui.label(t("hosts.dock_pick"));
    ui.add_space(8.0);
    for (region, key) in dock_regions() {
        let button = egui::Button::new(t(key))
            .min_size(egui::vec2(120.0, crate::mobile::TOUCH_MIN));
        if ui.add(button).clicked() {
            outcome = Some(Ok(region));
        }
    }
    ui.add_space(6.0);
    if ui.button(t("common.cancel")).clicked() {
        outcome = Some(Err(()));
    }
    outcome
}
