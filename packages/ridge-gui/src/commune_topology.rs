//! Commune topology and dispatch surface (CHG-167): groups, roster status
//! and group tasks projected from `get_teammate_topology` (host and
//! workspace scopes), plus the per-member dispatch wired to the kernel
//! `send_agent_message` contract. Refusals surface verbatim — a dead agent
//! binding never pretends to have queued a delivery, and live delivery
//! stays owned by the Commune live-provider slice.

use std::sync::mpsc::{channel, Receiver};

use eframe::egui;
use ridge_client::KernelEndpoint;
use serde_json::Value;

use crate::commune_panel::commune_call;

/// One refresh of both topology scopes. Each scope is the raw kernel
/// projection (groups / roster / groupTasks), kept honest to the contract.
pub struct TopologyView {
    pub host: Result<Value, String>,
    pub workspace: Result<Value, String>,
}

pub struct TopologyService {
    endpoint: KernelEndpoint,
    workspace_id: Option<String>,
    rx: Option<Receiver<TopologyView>>,
}

impl TopologyService {
    pub fn new(endpoint: KernelEndpoint, workspace_id: Option<String>) -> Self {
        Self {
            endpoint,
            workspace_id,
            rx: None,
        }
    }

    /// Background refresh of both scopes in one shot.
    pub fn refresh(&mut self) {
        let endpoint = self.endpoint.clone();
        let workspace_id = self.workspace_id.clone();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let host = commune_call(
                &endpoint,
                "get_teammate_topology",
                serde_json::json!({"groupScope": "host"}),
            );
            let workspace = match workspace_id {
                Some(id) => commune_call(
                    &endpoint,
                    "get_teammate_topology",
                    serde_json::json!({"workspaceId": id}),
                ),
                None => Ok(Value::Null),
            };
            let _ = tx.send(TopologyView { host, workspace });
        });
    }

    /// Single-consumer poll of the latest refresh.
    pub fn poll(&mut self) -> Option<TopologyView> {
        let rx = self.rx.as_ref()?;
        let mut latest = None;
        while let Ok(result) = rx.try_recv() {
            latest = Some(result);
        }
        latest
    }
}

/// Per-member dispatch drafts and the last outcome (receipt or verbatim
/// refusal).
#[derive(Default)]
pub struct DispatchState {
    pub drafts: std::collections::BTreeMap<String, String>,
    pub result: Option<String>,
}

/// Dispatch one message to one member under the kernel's exact contract.
/// Success returns the receipt; a dead binding or invalid identity is the
/// kernel's own refusal, returned verbatim.
pub fn dispatch_message(
    endpoint: &KernelEndpoint,
    workspace_id: &str,
    member: &Value,
    message: &str,
) -> Result<Value, String> {
    let args = serde_json::json!({
        "workspaceId": workspace_id,
        "agentId": member["agentId"],
        "generation": member["generation"],
        "lease": member["lease"],
        "message": message,
        "idempotency_key": uuid::Uuid::new_v4().to_string(),
    });
    commune_call(endpoint, "send_agent_message", args)
}

fn draw_scope(
    ui: &mut egui::Ui,
    endpoint: &KernelEndpoint,
    label: &str,
    scope: &Result<Value, String>,
    state: &mut DispatchState,
) {
    ui.heading(format!("topology · {label}"));
    let Ok(projection) = scope else {
        if let Err(error) = scope {
            ui.colored_label(egui::Color32::LIGHT_RED, error.clone());
        }
        return;
    };
    if let Some(groups) = projection["groups"].as_array() {
        ui.label(format!("groups ({})", groups.len()));
        for group in groups {
            ui.label(format!(
                "  {} rev {}",
                group["name"].as_str().unwrap_or("?"),
                group["revision"].as_u64().unwrap_or(0)
            ));
        }
    }
    if let Some(tasks) = projection["groupTasks"].as_array() {
        ui.label(format!("group tasks ({})", tasks.len()));
        for task in tasks {
            ui.label(format!(
                "  {} {} counts {:?}",
                task["groupTaskId"].as_str().unwrap_or("?"),
                task["action"].as_str().unwrap_or(""),
                task["counts"]
            ));
        }
    }
    let workspace = projection["workspaceId"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_default();
    if let Some(roster) = projection["roster"].as_array() {
        ui.label(format!("roster ({})", roster.len()));
        for member in roster {
            let agent_id = member["agentId"].as_str().unwrap_or("?").to_string();
            ui.horizontal_wrapped(|ui| {
                ui.label(format!(
                    "{} · {} · {}",
                    member["name"].as_str().unwrap_or(&agent_id),
                    member["status"].as_str().unwrap_or("?"),
                    member["activity"].as_str().unwrap_or("?")
                ));
                if member["canSend"] == Value::Bool(true) {
                    let draft = state.drafts.entry(agent_id.clone()).or_default();
                    ui.text_edit_singleline(draft);
                    if ui.button("send").clicked() {
                        state.result = Some(
                            match dispatch_message(endpoint, &workspace, member, draft) {
                                Ok(receipt) => format!("dispatched: {receipt}"),
                                Err(refusal) => refusal,
                            },
                        );
                    }
                }
            });
        }
    }
}

/// Draw the full topology surface (both scopes) with dispatch inputs.
pub fn draw(
    ui: &mut egui::Ui,
    endpoint: &KernelEndpoint,
    view: Option<&TopologyView>,
    state: &mut DispatchState,
) {
    let Some(view) = view else {
        ui.label("loading…");
        return;
    };
    draw_scope(ui, endpoint, "host", &view.host, state);
    match &view.workspace {
        Ok(Value::Null) => {}
        scope => draw_scope(ui, endpoint, "workspace", scope, state),
    }
    if let Some(result) = &state.result {
        ui.separator();
        ui.monospace(result);
    }
}
