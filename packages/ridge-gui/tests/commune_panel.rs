//! Commune panel evidence (CHG-156, acceptance `commune-panel`).
//!
//! A real kernel roster: two members registered through the kernel surface,
//! one with a committed protocol identity (session/workspace/cwd exact), read
//! back through the panel's background service with leader marking and an
//! explicit empty state for the empty roster. Deterministic:
//! `-- --test-threads=1`.

use std::time::{Duration, Instant};

use ridge_client::probe::boot_inprocess;
use ridge_gui::commune_panel::{commune_call, CommuneService, RosterView};
use ridge_gui::commune_topology::{self, TopologyService, TopologyView};
use ridge_kernel::client;
use serde_json::json;

#[test]
fn topology_projects_roster_groups_and_tasks() {
    let root = std::env::temp_dir().join(format!("ridge-commune-{}", uuid::Uuid::new_v4()));
    let kernel = boot_inprocess(root.clone()).expect("kernel boot");
    let endpoint = kernel.endpoint.clone();

    // Create a REAL workspace through the terminal lifecycle, then commit a
    // member identity into it.
    let workspace = uuid::Uuid::new_v4().to_string();
    let pane = uuid::Uuid::new_v4().to_string();
    let status = client::request_json(&endpoint, "GET", "/v1/status", None).expect("status");
    let epoch = status["runtime_epoch"].as_str().unwrap_or_default().to_string();
    let created = client::request_json(
        &endpoint,
        "POST",
        "/v1/domain/commands",
        Some(&json!({
            "method": "create_independent_terminal",
            "args": {
                "workspaceId": workspace,
                "paneId": pane,
                "runtimeEpoch": epoch,
                "entry": "dashboard",
                "cwd": root.display().to_string(),
            },
            "native": true,
            "roots": [],
            "connectionId": uuid::Uuid::new_v4(),
        })),
    )
    .expect("create terminal");
    assert_eq!(created.get("ok").and_then(|v| v.as_bool()), Some(true), "{created}");
    let response = client::request_json(
        &endpoint,
        "POST",
        "/v1/domain/agents/roster",
        Some(&json!({"id": "agent-topo", "name": "claude", "pane_id": 1})),
    )
    .expect("roster add");
    assert_eq!(response.get("ok").and_then(|v| v.as_bool()), Some(true));
    let commit = client::request_json(
        &endpoint,
        "POST",
        "/v1/domain/agents/identities/commit",
        Some(&json!({
            "agent_id": "agent-topo",
            "session_id": "sess-topo",
            "workspace_id": workspace,
            "pane_id": "pane-1",
            "cwd": "C:/work/repo",
            "executable": "claude",
            "argv": [],
            "generation": 3,
            "lease": "lease-topo",
            "lifecycle": "Online",
            "online": true,
            "last_seen_unix_ms": 1763500000000u64,
            "capabilities": ["chat"],
        })),
    )
    .expect("identity commit");
    assert_eq!(commit.get("ok").and_then(|v| v.as_bool()), Some(true));

    // Both topology scopes project the honest kernel shape.
    let mut service = TopologyService::new(endpoint.clone(), Some(workspace.clone()));
    service.refresh();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    let view: TopologyView = loop {
        if let Some(view) = service.poll() {
            break view;
        }
        assert!(std::time::Instant::now() < deadline, "topology deadline");
        std::thread::sleep(std::time::Duration::from_millis(25));
    };
    let host = view.host.expect("host scope");
    assert!(host["groups"].is_array(), "host groups: {host}");
    assert!(host["groupTasks"].is_array(), "host group tasks: {host}");
    let workspace_projection = view.workspace.expect("workspace scope");
    assert!(
        workspace_projection["groups"].is_array()
            && workspace_projection["groupTasks"].is_array()
            && workspace_projection["roster"].is_array(),
        "workspace projection shape: {workspace_projection}"
    );
}

#[test]
fn dispatch_refuses_dead_bindings_and_bad_identities_honestly() {
    let root = std::env::temp_dir().join(format!("ridge-commune-{}", uuid::Uuid::new_v4()));
    let kernel = boot_inprocess(root.clone()).expect("kernel boot");
    let endpoint = kernel.endpoint.clone();

    // A registered member with a committed identity but NO live session.
    let response = client::request_json(
        &endpoint,
        "POST",
        "/v1/domain/agents/roster",
        Some(&json!({"id": "agent-dead", "name": "codex", "pane_id": 2})),
    )
    .expect("roster add");
    assert_eq!(response.get("ok").and_then(|v| v.as_bool()), Some(true));
    let commit = client::request_json(
        &endpoint,
        "POST",
        "/v1/domain/agents/identities/commit",
        Some(&json!({
            "agent_id": "agent-dead",
            "session_id": "sess-dead",
            "workspace_id": "ws-dead",
            "pane_id": "pane-2",
            "cwd": "C:/work/repo",
            "executable": "codex",
            "argv": [],
            "generation": 7,
            "lease": "lease-dead",
            "lifecycle": "Online",
            "online": true,
            "last_seen_unix_ms": 1763500000000u64,
            "capabilities": ["chat"],
        })),
    )
    .expect("identity commit");
    assert_eq!(commit.get("ok").and_then(|v| v.as_bool()), Some(true));

    // Exact identity, dead binding: the kernel refuses verbatim — nothing
    // pretends to have been queued.
    let member = json!({"agentId": "agent-dead", "generation": 7, "lease": "lease-dead"});
    let refusal = commune_topology::dispatch_message(&endpoint, "ws-dead", &member, "hello")
        .expect_err("dead binding must be refused");
    assert!(
        refusal.contains("no longer live"),
        "honest refusal, got: {refusal}"
    );

    // Missing generation: the exact-identity gate refuses before anything.
    let incomplete = json!({"agentId": "agent-dead", "lease": "lease-dead"});
    let refusal = commune_topology::dispatch_message(&endpoint, "ws-dead", &incomplete, "hello")
        .expect_err("incomplete identity must be refused");
    assert!(
        refusal.contains("exact generation and lease"),
        "identity gate, got: {refusal}"
    );
}

#[test]
fn history_reads_committed_workspace_memory() {
    let root = std::env::temp_dir().join(format!("ridge-commune-{}", uuid::Uuid::new_v4()));
    let kernel = boot_inprocess(root.clone()).expect("kernel boot");
    let endpoint = kernel.endpoint.clone();
    let workspace = uuid::Uuid::new_v4().to_string();

    // Commit real memory content through the kernel contract.
    commune_call(
        &endpoint,
        "set_workspace_memory",
        json!({"workspaceId": workspace, "goal": "ship the rewrite", "tasks": ["t1", "t2"]}),
    )
    .expect("memory write");

    let mut service = ridge_gui::commune_history::HistoryService::new(
        endpoint.clone(),
        workspace.clone(),
    );
    service.refresh();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    let view = loop {
        if let Some(view) = service.poll() {
            break view;
        }
        assert!(std::time::Instant::now() < deadline, "history deadline");
        std::thread::sleep(std::time::Duration::from_millis(25));
    };
    let document = view.document.expect("memory read");
    assert_eq!(document["goal"], "ship the rewrite", "{document}");
    assert_eq!(document["tasks"], json!(["t1", "t2"]), "{document}");
}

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

// ── History count / unread signal (CHG-197) ───────────────────────────

#[test]
fn history_count_reads_arrays_and_entry_lists() {
    use ridge_gui::commune_history::history_count;
    let array = Ok(serde_json::json!([{ "a": 1 }, { "b": 2 }, { "c": 3 }]));
    assert_eq!(history_count(&array), 3);
    let entries = Ok(serde_json::json!({ "entries": [{ }, { }] }));
    assert_eq!(history_count(&entries), 2);
    assert_eq!(history_count(&Ok(serde_json::json!({}))), 0);
    assert_eq!(history_count(&Err("offline".into())), 0);
}
