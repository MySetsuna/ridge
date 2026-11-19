//! Host connection evidence for the Rust+egui skeleton (CHG-142, node
//! L3-EGUI-CLIENT-RUNTIME acceptance check `host-connection`).
//!
//! Deterministic scenario on a REAL in-process kernel: cold boot, typed
//! connect, terminal spawn through the product command path, a marker that
//! can only arrive via real PTY execution, an ordered resize observed on the
//! kernel, detach that keeps the session, and explicit destroy that reclaims
//! it. No mocks, no timing races beyond bounded deadlines.
//!
//! Run with `-- --test-threads=1`: the harness sets kernel env vars, which are
//! process-global.

use ridge_client::probe;

#[test]
fn host_connection_cold_boot_marker_detach() {
    let report = probe::self_check().expect("host connection self check");

    // PTY_EXECUTION: the marker line only exists if a real shell executed the
    // arithmetic command and the bytes flowed through the output lease.
    assert!(
        report.marker_seen,
        "PTY_EXECUTION: marker line must arrive via real PTY output"
    );
    assert!(report.output_bytes > 0, "output bytes must be accounted");

    // CLIENT_MODEL: typed events crossed the link in the phases below, and the
    // resize command reached the kernel's pane state.
    assert!(report.resize_observed, "resize must be observed on the kernel");
    assert_eq!(
        report.event_order,
        vec!["connected", "pane_ready", "marker", "resized", "detached"],
        "CLIENT_MODEL: phase order must be exact"
    );

    // Detach keeps the session; destroy reclaims the resource.
    assert!(
        report.pane_alive_after_detach,
        "detach must not destroy the session"
    );
    assert!(report.pane_gone_after_destroy, "destroy must reclaim the pane");
}
