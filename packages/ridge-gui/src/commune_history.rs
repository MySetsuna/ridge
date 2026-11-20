//! Commune workspace history surface (CHG-167): the workspace-memory
//! document (goal / constraints / tasks) read through the kernel's
//! `get_workspace_memory` contract. Read-only this round — writing and
//! retiring stay with their owners.

use std::sync::mpsc::{channel, Receiver};

use eframe::egui;
use ridge_client::KernelEndpoint;
use serde_json::Value;

use crate::commune_panel::commune_call;

pub struct HistoryView {
    pub document: Result<Value, String>,
}

pub struct HistoryService {
    endpoint: KernelEndpoint,
    workspace_id: String,
    rx: Option<Receiver<HistoryView>>,
}

impl HistoryService {
    pub fn new(endpoint: KernelEndpoint, workspace_id: String) -> Self {
        Self {
            endpoint,
            workspace_id,
            rx: None,
        }
    }

    /// Background read of the workspace memory document.
    pub fn refresh(&mut self) {
        let endpoint = self.endpoint.clone();
        let workspace_id = self.workspace_id.clone();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let document = commune_call(
                &endpoint,
                "get_workspace_memory",
                serde_json::json!({"workspaceId": workspace_id}),
            );
            let _ = tx.send(HistoryView { document });
        });
    }

    /// Single-consumer poll of the latest read.
    pub fn poll(&mut self) -> Option<HistoryView> {
        let rx = self.rx.as_ref()?;
        let mut latest = None;
        while let Ok(result) = rx.try_recv() {
            latest = Some(result);
        }
        latest
    }
}

/// Draw the memory document: goal, constraints and tasks, or the explicit
/// empty/refusal state.
pub fn draw(ui: &mut egui::Ui, view: Option<&HistoryView>) {
    ui.heading("workspace history");
    let Some(view) = view else {
        ui.label("loading…");
        return;
    };
    match &view.document {
        Err(error) => {
            ui.colored_label(egui::Color32::LIGHT_RED, error.clone());
        }
        Ok(document) => {
            if document.as_object().is_some_and(|object| object.is_empty()) {
                ui.label("no workspace memory recorded (all workspaces)");
                return;
            }
            if let Some(goal) = document["goal"].as_str() {
                ui.label(format!("goal: {goal}"));
            }
            if let Some(constraints) = document["constraints"].as_array() {
                ui.label(format!("constraints ({})", constraints.len()));
                for constraint in constraints {
                    if let Some(text) = constraint.as_str() {
                        ui.label(format!("  · {text}"));
                    }
                }
            }
            if let Some(tasks) = document["tasks"].as_array() {
                ui.label(format!("tasks ({})", tasks.len()));
                for task in tasks {
                    ui.monospace(format!("{task}"));
                }
            }
        }
    }
}
