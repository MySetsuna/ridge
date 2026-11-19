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

/// Render the read-only roster: leader marker, member name/role/pane, and
/// protocol binding details for any identity a member has committed.
pub fn draw(ui: &mut eframe::egui::Ui, view: Option<&RosterView>) {
    ui.heading("Commune");
    let Some(view) = view else {
        ui.label("loading…");
        return;
    };
    if view.roster.is_empty() {
        ui.label("no members registered");
        return;
    }
    for member in &view.roster {
        let leader = view.leader_id.as_deref() == Some(member.id.as_str());
        let marker = if leader { "★ " } else { "" };
        ui.horizontal_wrapped(|ui| {
            ui.label(format!(
                "{marker}{} ({:?}, pane {})",
                member.name, member.role, member.pane_id
            ));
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
                ui.small(format!(
                    "protocol: {protocol}; session {}; ws {}; cwd {}",
                    identity.session_id, identity.workspace_id, identity.cwd
                ));
            });
        }
    }
}
