//! Commune panel slice 1 (CHG-156): read-only member roster from the
//! kernel's Agent/Commune surface (the same chain the CLI and remote use).
//! Fetching runs on a one-shot background thread; an empty roster shows the
//! explicit empty state, never a fake member.

use std::sync::mpsc::{channel, Receiver};

use ridge_core::teammate::communication::AgentIdentity;
use ridge_core::teammate::model::Teammate;
use ridge_kernel::client::{self, KernelAgentRosterSnapshot};
use ridge_kernel::registry::KernelEndpoint;

pub struct RosterView {
    pub leader_id: Option<String>,
    pub roster: Vec<Teammate>,
    pub agent_identities: Vec<AgentIdentity>,
}

pub struct CommuneService {
    endpoint: KernelEndpoint,
    rx: Option<Receiver<Result<RosterView, String>>>,
}

impl CommuneService {
    pub fn new(endpoint: KernelEndpoint) -> Self {
        Self {
            endpoint,
            rx: None,
        }
    }

    pub fn refresh(&mut self) {
        let endpoint = self.endpoint.clone();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let result = client::read_domain_agent_roster(&endpoint).map(
                |KernelAgentRosterSnapshot {
                     leader_id,
                     roster,
                     agent_identities,
                 }| RosterView {
                    leader_id,
                    roster,
                    agent_identities,
                },
            );
            let _ = tx.send(result);
        });
    }

    pub fn poll(&mut self) -> Option<Result<RosterView, String>> {
        let mut latest = None;
        if let Some(rx) = &self.rx {
            while let Ok(result) = rx.try_recv() {
                latest = Some(result);
            }
        }
        latest
    }
}

/// Global-scope empty roster label (CHG-133): members aggregate ALL
/// workspaces, so the empty state must not claim workspace-local scope.
pub const EMPTY_ROSTER_LABEL: &str = "no members registered (all workspaces)";

/// Render the read-only roster: leader marker, member name/role/pane, and
/// protocol binding details for any identity a member has committed.
pub fn draw(ui: &mut eframe::egui::Ui, view: Option<&RosterView>) {
    ui.heading(crate::i18n::t("commune.title"));
    let Some(view) = view else {
        ui.label(crate::i18n::t("common.loading"));
        return;
    };
    if view.roster.is_empty() {
        ui.label(crate::i18n::t("commune.empty_roster"));
        return;
    }
    for member in &view.roster {
        // CHG-203: one hover-row rhythm; the leader mark is a pill
        // (never the "★" text glyph), role dims, the pane id anchors
        // right as a keycap.
        let leader = view.leader_id.as_deref() == Some(member.id.as_str());
        let (rect, _) = crate::ui_kit::hover_row(ui);
        ui.scope_builder(eframe::egui::UiBuilder::new().max_rect(rect), |ui| {
            ui.horizontal(|ui| {
                if leader {
                    let _ = crate::ui_kit::pill(
                        ui,
                        crate::i18n::t("commune.leader"),
                        ui.visuals().selection.bg_fill,
                    );
                }
                ui.label(
                    eframe::egui::RichText::new(&member.name)
                        .size(crate::ui_kit::TEXT_SM)
                        .strong(),
                );
                ui.label(
                    eframe::egui::RichText::new(format!("{:?}", member.role))
                        .size(crate::ui_kit::TEXT_XS)
                        .weak(),
                );
                ui.with_layout(
                    eframe::egui::Layout::right_to_left(eframe::egui::Align::Center),
                    |ui| {
                        let _ = crate::ui_kit::keycap(ui, &format!("pane {}", member.pane_id));
                    },
                );
            });
        });
        for identity in view
            .agent_identities
            .iter()
            .filter(|identity| identity.agent_id == member.id)
        {
            let protocol = identity
                .protocol_binding
                .as_ref()
                .map(|binding| format!("{binding:?}"))
                .unwrap_or_else(|| "unbound".to_string());
            ui.indent(identity.session_id.clone(), |ui| {
                ui.label(
                    eframe::egui::RichText::new(format!(
                        "protocol: {protocol}; session {}; ws {}; cwd {}",
                        identity.session_id, identity.workspace_id, identity.cwd
                    ))
                    .size(crate::ui_kit::TEXT_XS)
                    .weak(),
                );
            });
        }
    }
}


/// Approval interactions (CHG-160 slice 1): HITL decisions, the human-in-
/// the-loop switch, execution rejections and orchestration health — all
/// through the kernel commune dispatch (same chain as CLI/remote). Fetching
/// and actions run on one-shot background threads.
pub struct ApprovalView {
    pub hitl_enabled: Option<bool>,
    pub decisions: Vec<serde_json::Value>,
    pub rejections: Vec<serde_json::Value>,
    pub health: Option<serde_json::Value>,
    pub error: Option<String>,
}

pub struct ApprovalService {
    endpoint: KernelEndpoint,
    rx: Option<Receiver<Result<ApprovalView, String>>>,
}

pub fn commune_call(
    endpoint: &KernelEndpoint,
    method: &str,
    args: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let request = serde_json::json!({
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
        Err(response
            .get("error")
            .map(|error| error.to_string())
            .unwrap_or_else(|| response.to_string()))
    }
}

impl ApprovalService {
    pub fn new(endpoint: KernelEndpoint) -> Self {
        Self {
            endpoint,
            rx: None,
        }
    }

    /// Background refresh of the whole approval surface.
    pub fn refresh(&mut self) {
        let endpoint = self.endpoint.clone();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let result = (|| {
                let hitl = commune_call(&endpoint, "get_hitl_enabled", serde_json::json!({}))
                    .ok()
                    .and_then(|value| value.as_bool());
                let decisions = commune_call(&endpoint, "list_hitl_decisions", serde_json::json!({}))
                    .map(|value| {
                        if value.is_array() {
                            value
                        } else {
                            value
                                .get("decisions")
                                .cloned()
                                .unwrap_or(serde_json::Value::Array(vec![]))
                        }
                    })
                    .unwrap_or(serde_json::Value::Array(vec![]));
                let rejections = commune_call(
                    &endpoint,
                    "list_execution_rejections_local",
                    serde_json::json!({}),
                )
                .map(|value| {
                    if value.is_array() {
                        value
                    } else {
                        value
                            .get("rejections")
                            .cloned()
                            .unwrap_or(serde_json::Value::Array(vec![]))
                    }
                })
                .unwrap_or(serde_json::Value::Array(vec![]));
                let health = commune_call(&endpoint, "get_orchestration_health", serde_json::json!({})).ok();
                Ok(ApprovalView {
                    hitl_enabled: hitl,
                    decisions: decisions.as_array().cloned().unwrap_or_default(),
                    rejections: rejections.as_array().cloned().unwrap_or_default(),
                    health,
                    error: None,
                })
            })();
            let _ = tx.send(result);
        });
    }

    /// Background action: toggle the human-in-the-loop switch.
    pub fn set_hitl(&mut self, enabled: bool) {
        let endpoint = self.endpoint.clone();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let result = commune_call(
                &endpoint,
                "set_hitl_enabled",
                serde_json::json!({"enabled": enabled}),
            )
            .map(|_| ApprovalView {
                hitl_enabled: Some(enabled),
                decisions: Vec::new(),
                rejections: Vec::new(),
                health: None,
                error: None,
            })
            .map_err(|error| error);
            let _ = tx.send(result);
        });
    }

    /// Background action: dismiss one execution rejection by id.
    pub fn dismiss_rejection(&mut self, id: String) {
        let endpoint = self.endpoint.clone();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let result = commune_call(
                &endpoint,
                "dismiss_execution_rejection",
                serde_json::json!({"id": id}),
            )
            .map(|_| ApprovalView {
                hitl_enabled: None,
                decisions: Vec::new(),
                rejections: Vec::new(),
                health: None,
                error: None,
            })
            .map_err(|error| error);
            let _ = tx.send(result);
        });
    }

    pub fn poll(&mut self) -> Option<Result<ApprovalView, String>> {
        let mut latest = None;
        if let Some(rx) = &self.rx {
            while let Ok(result) = rx.try_recv() {
                latest = Some(result);
            }
        }
        latest
    }
}

/// Render the approval surface: HITL switch, decisions (explicit empty
/// state), rejections with per-item dismiss, orchestration health.
pub fn draw_approval(
    ui: &mut eframe::egui::Ui,
    view: Option<&ApprovalView>,
    on_toggle_hitl: &mut bool,
    on_dismiss: &mut Option<String>,
) {
    ui.heading(crate::i18n::t("commune.tasks"));
    let Some(view) = view else {
        ui.label(crate::i18n::t("common.loading"));
        return;
    };
    if let Some(error) = &view.error {
        ui.colored_label(eframe::egui::Color32::LIGHT_RED, error);
    }
    ui.horizontal(|ui| {
        ui.label(crate::i18n::t("commune.hitl"));
        let mut enabled = view.hitl_enabled.unwrap_or(false);
        if ui
            .checkbox(&mut enabled, crate::i18n::t("commune.hitl_toggle"))
            .changed()
        {
            *on_toggle_hitl = true;
        }
        ui.label(format!(
            "{}: {}",
            crate::i18n::t("commune.decisions"),
            view.decisions.len()
        ));
    });
    if view.decisions.is_empty() {
        ui.small(crate::i18n::t("commune.no_pending"));
    } else {
        for decision in view.decisions.iter().take(16) {
            ui.monospace(format!("{decision}"));
        }
    }
    ui.separator();
    ui.label(crate::i18n::t_fmt(
        "commune.rejections_fmt",
        &[("count", &view.rejections.len().to_string())],
    ));
    if view.rejections.is_empty() {
        ui.small(crate::i18n::t("commune.no_rejections"));
    } else {
        for rejection in &view.rejections {
            ui.horizontal_wrapped(|ui| {
                ui.monospace(format!("{rejection}"));
                if ui.small_button(crate::i18n::t("common.dismiss")).clicked() {
                    if let Some(id) = rejection.get("id").and_then(|v| v.as_str()) {
                        *on_dismiss = Some(id.to_string());
                    }
                }
            });
        }
    }
    if let Some(health) = &view.health {
        ui.separator();
        ui.small(crate::i18n::t_fmt("commune.health_fmt", &[("health", &health.to_string())]));
    }
}
