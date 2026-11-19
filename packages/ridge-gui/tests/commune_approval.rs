//! Commune approval evidence (CHG-160, acceptance `commune-approval`).
//!
//! Real kernel commune surface round-trips: the HITL switch persists both
//! ways, decisions start in the explicit empty state, an execution
//! rejection registers / lists / dismisses, and orchestration health reads
//! back — all through the commune dispatch command envelope (the same chain
//! the CLI and remote use). Deterministic: `-- --test-threads=1`.

use std::time::{Duration, Instant};

use ridge_client::probe::boot_inprocess;
use ridge_gui::commune_panel::{commune_call, ApprovalService, ApprovalView};
use ridge_kernel::registry::KernelEndpoint;
use serde_json::json;

fn wait_view(service: &mut ApprovalService, what: &str) -> ApprovalView {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if let Some(result) = service.poll() {
            return result.expect("approval fetch");
        }
        assert!(Instant::now() < deadline, "{what} deadline");
        std::thread::sleep(Duration::from_millis(25));
    }
}

fn wait_ok(service: &mut ApprovalService, what: &str) {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if let Some(result) = service.poll() {
            result.expect(what);
            return;
        }
        assert!(Instant::now() < deadline, "{what} deadline");
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[test]
fn commune_approval_round_trips() {
    let root = std::env::temp_dir().join(format!("ridge-approval-{}", uuid::Uuid::new_v4()));
    let kernel = boot_inprocess(root.clone()).expect("kernel boot");
    let endpoint: KernelEndpoint = kernel.endpoint.clone();

    // HITL switch: set true, then read back through the service.
    let mut service = ApprovalService::new(endpoint.clone());
    service.set_hitl(true);
    wait_ok(&mut service, "set hitl true");
    service.refresh();
    let view = wait_view(&mut service, "hitl readback");
    assert_eq!(view.hitl_enabled, Some(true), "HITL must persist as enabled");

    // Switch back off and confirm.
    service.set_hitl(false);
    wait_ok(&mut service, "set hitl false");
    service.refresh();
    let view = wait_view(&mut service, "hitl readback 2");
    assert_eq!(view.hitl_enabled, Some(false), "HITL must persist as disabled");

    // Decisions: explicit empty state on a fresh kernel.
    assert!(view.decisions.is_empty(), "fresh kernel has no decisions");
    // Health reads through the same chain.
    assert!(view.health.is_some(), "orchestration health must be readable");

    // Execution rejection lifecycle: register → list → dismiss → gone.
    // The registry mints its own id, so dismiss follows the listed item.
    let registered = commune_call(
        &endpoint,
        "report_execution_rejection",
        json!({
            "initiator": "matrix-fixture",
            "action": "",
            "executor": "acceptance-matrix",
            "policySource": "test-policy",
            "requestId": "req-17",
            "reason": "matrix fixture rejection",
            "nextStep": "dismiss after verification",
        }),
    );
    assert!(registered.is_ok(), "rejection register: {registered:?}");
    service.refresh();
    let view = wait_view(&mut service, "rejection list");
    let listed_id = view
        .rejections
        .iter()
        .find_map(|rejection| rejection.get("id").and_then(|v| v.as_str()).map(str::to_string))
        .expect("the registered rejection must be listed");
    service.dismiss_rejection(listed_id.clone());
    wait_ok(&mut service, "dismiss");
    service.refresh();
    let view = wait_view(&mut service, "rejection gone");
    assert!(
        !view
            .rejections
            .iter()
            .any(|rejection| rejection.get("id").and_then(|v| v.as_str()) == Some(listed_id.as_str())),
        "dismissed rejection must leave the list: {:?}",
        view.rejections
    );
}
