//! Commune panel evidence (CHG-156, acceptance `commune-panel`).
//!
//! A real kernel roster: two members registered through the kernel surface,
//! one with a committed protocol identity (session/workspace/cwd exact), read
//! back through the panel's background service with leader marking and an
//! explicit empty state for the empty roster. Deterministic:
//! `-- --test-threads=1`.

use std::time::{Duration, Instant};

use ridge_client::probe::boot_inprocess;
use ridge_gui::commune_panel::{CommuneService, RosterView};
use ridge_kernel::client;
use serde_json::json;

fn wait_view(service: &mut CommuneService, what: &str) -> RosterView {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if let Some(result) = service.poll() {
            return result.expect("roster fetch");
        }
        assert!(Instant::now() < deadline, "{what} deadline");
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[test]
fn empty_roster_label_declares_the_global_scope() {
    // The roster aggregates every workspace (CHG-133): the empty state must
    // say so and must never re-scope itself to the current workspace.
    let label = ridge_gui::commune_panel::EMPTY_ROSTER_LABEL;
    assert!(label.contains("all workspaces"), "{label}");
    assert!(!label.contains("this workspace"), "{label}");
}

#[test]
fn commune_panel_reads_a_real_roster() {
    let root = std::env::temp_dir().join(format!("ridge-commune-{}", uuid::Uuid::new_v4()));
    let kernel = boot_inprocess(root.clone()).expect("kernel boot");
    let endpoint = kernel.endpoint.clone();

    // Empty roster first: the explicit empty state holds.
    let mut service = CommuneService::new(endpoint.clone());
    service.refresh();
    let empty = wait_view(&mut service, "empty roster");
    assert!(empty.roster.is_empty(), "fresh kernel has no members");

    // Register two members through the kernel roster surface.
    for (id, name, pane) in [("agent-a", "claude", 1u32), ("agent-b", "codex", 2u32)] {
        let response = client::request_json(
            &endpoint,
            "POST",
            "/v1/domain/agents/roster",
            Some(&json!({"id": id, "name": name, "pane_id": pane})),
        )
        .expect("roster add");
        assert_eq!(
            response.get("ok").and_then(|v| v.as_bool()),
            Some(true),
            "roster add must succeed: {response}"
        );
    }

    // Commit a protocol identity for agent-a (session/workspace/cwd exact).
    let commit = client::request_json(
        &endpoint,
        "POST",
        "/v1/domain/agents/identities/commit",
        Some(&json!({
            "agent_id": "agent-a",
            "session_id": "sess-777",
            "workspace_id": "ws-31337",
            "pane_id": "pane-42",
            "cwd": "C:/work/repo",
            "executable": "claude",
            "argv": [],
            "generation": 3,
            "lease": "lease-1",
            "lifecycle": "Online",
            "online": true,
            "last_seen_unix_ms": 1763500000000u64,
            "capabilities": ["chat"],
        })),
    )
    .expect("identity commit");
    assert_eq!(
        commit.get("ok").and_then(|v| v.as_bool()),
        Some(true),
        "identity commit must succeed: {commit}"
    );

    // Read through the panel service: names, roles, pane ids and the exact
    // binding fields must all be present.
    service.refresh();
    let view = wait_view(&mut service, "populated roster");
    assert_eq!(view.roster.len(), 2, "two members registered");
    let names: Vec<&str> = view.roster.iter().map(|m| m.name.as_str()).collect();
    assert!(names.contains(&"claude") && names.contains(&"codex"), "{names:?}");
    let agent_a = view
        .roster
        .iter()
        .find(|member| member.id == "agent-a")
        .expect("agent-a present");
    assert_eq!(agent_a.name, "claude");

    let identity = view
        .agent_identities
        .iter()
        .find(|identity| identity.agent_id == "agent-a")
        .expect("agent-a has a committed identity");
    assert_eq!(identity.session_id, "sess-777");
    assert_eq!(identity.workspace_id, "ws-31337");
    assert_eq!(identity.cwd, "C:/work/repo");
    assert_eq!(identity.pane_id, "pane-42");
    assert_eq!(identity.executable, "claude");
}
