//! Attach recovery evidence (CHG-133, acceptance `attach-recovery`).
//!
//! The cooperative link retries a failed attach boundedly on the original
//! creation identity — never re-creating or restarting the process — and
//! surfaces an explicit failure when recovery is impossible. The transport
//! is an in-memory flake simulation, so the run is deterministic without a
//! real kernel. Deterministic: `-- --test-threads=1`.

use std::cell::RefCell;
use std::rc::Rc;

use ridge_client::events::{HostCommand, HostEvent};
use ridge_client::ids::{CommandId, PaneId, PaneKey, WorkspaceId};
use ridge_client::transport::{CoopLink, KernelTransport, PollOutcome};
use serde_json::Value;
use uuid::Uuid;

#[derive(Default)]
struct FlakeState {
    attach_failures_left: usize,
    attach_calls: usize,
    creates: usize,
}

struct FlakyTransport {
    state: Rc<RefCell<FlakeState>>,
}

impl KernelTransport for FlakyTransport {
    fn status_epoch(&self) -> Result<String, String> {
        Ok("epoch-attach-recovery".into())
    }

    fn create_terminal(&self, _args: Value) -> Result<(), String> {
        self.state.borrow_mut().creates += 1;
        Ok(())
    }

    fn write_stdin(&self, _pane: &PaneKey, _bytes: &[u8]) -> Result<(), String> {
        Ok(())
    }

    fn resize(&self, _pane: &PaneKey, _cols: u16, _rows: u16) -> Result<(), String> {
        Ok(())
    }

    fn destroy(&self, _pane: &PaneKey) -> Result<(), String> {
        Ok(())
    }

    fn attach(&self, _pane: &PaneKey, _after_seq: Option<u64>) -> Result<Uuid, String> {
        let mut state = self.state.borrow_mut();
        state.attach_calls += 1;
        if state.attach_failures_left > 0 {
            state.attach_failures_left -= 1;
            return Err("attach flake".into());
        }
        Ok(Uuid::new_v4())
    }

    fn poll_output(
        &self,
        _pane: &PaneKey,
        _lease: Uuid,
        _timeout_ms: u64,
        _max_frames: usize,
    ) -> Result<PollOutcome, String> {
        Ok(PollOutcome::Timeout)
    }
}

fn drive_until(
    link: &mut CoopLink<FlakyTransport>,
    mut want: impl FnMut(&[HostEvent]) -> bool,
) -> Vec<HostEvent> {
    let mut seen = Vec::new();
    for _ in 0..64 {
        link.pump();
        seen.extend(link.drain_events());
        if want(&seen) {
            return seen;
        }
    }
    panic!("link never reached the expected state; events={seen:?}");
}

#[test]
fn failed_attach_recovers_without_recreating_the_process() {
    let state = Rc::new(RefCell::new(FlakeState {
        attach_failures_left: 2,
        ..FlakeState::default()
    }));
    let mut link = CoopLink::new(FlakyTransport {
        state: state.clone(),
    });
    let workspace = WorkspaceId::new();
    let pane = PaneId::new();
    let key = PaneKey::new(workspace, pane);
    link.send(HostCommand::SpawnTerminal {
        id: CommandId(1),
        workspace,
        pane,
        entry: "dashboard".into(),
        cwd: std::env::temp_dir().display().to_string(),
    })
    .expect("queue spawn");
    let events = drive_until(&mut link, |events| {
        events
            .iter()
            .any(|event| matches!(event, HostEvent::CommandFinished { ok: true, .. }))
    });
    assert!(
        events
            .iter()
            .any(|event| matches!(event, HostEvent::PaneReady { pane: ready, .. } if *ready == key)),
        "{events:?}"
    );
    let state = state.borrow();
    assert_eq!(state.creates, 1, "recovery must not re-create the process");
    assert_eq!(state.attach_calls, 3, "two flakes then success on identity");
}

#[test]
fn exhausted_attach_attempts_fail_loudly_after_one_create() {
    let state = Rc::new(RefCell::new(FlakeState {
        attach_failures_left: usize::MAX,
        ..FlakeState::default()
    }));
    let mut link = CoopLink::new(FlakyTransport {
        state: state.clone(),
    });
    let workspace = WorkspaceId::new();
    let pane = PaneId::new();
    link.send(HostCommand::SpawnTerminal {
        id: CommandId(1),
        workspace,
        pane,
        entry: "dashboard".into(),
        cwd: std::env::temp_dir().display().to_string(),
    })
    .expect("queue spawn");
    let events = drive_until(&mut link, |events| {
        events
            .iter()
            .any(|event| matches!(event, HostEvent::CommandFinished { ok: false, .. }))
    });
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, HostEvent::PaneReady { .. })),
        "no readiness without an attach: {events:?}"
    );
    let state = state.borrow();
    assert_eq!(state.creates, 1, "failure must not spawn duplicates");
    assert_eq!(state.attach_calls, 3, "attempts stay bounded");
}

#[test]
fn detach_keeps_the_session_and_stops_watching() {
    let state = Rc::new(RefCell::new(FlakeState::default()));
    let mut link = CoopLink::new(FlakyTransport {
        state: state.clone(),
    });
    let workspace = WorkspaceId::new();
    let pane = PaneId::new();
    link.send(HostCommand::SpawnTerminal {
        id: CommandId(1),
        workspace,
        pane,
        entry: "dashboard".into(),
        cwd: std::env::temp_dir().display().to_string(),
    })
    .expect("queue spawn");
    drive_until(&mut link, |events| {
        events
            .iter()
            .any(|event| matches!(event, HostEvent::PaneReady { .. }))
    });
    link.send(HostCommand::Detach { id: CommandId(2) })
        .expect("queue detach");
    let events = drive_until(&mut link, |events| {
        events
            .iter()
            .any(|event| matches!(event, HostEvent::Detached { .. }))
    });
    assert!(
        events
            .iter()
            .any(|event| matches!(event, HostEvent::Detached { .. })),
        "{events:?}"
    );
    // Detach drops watches only: the Host session is untouched and further
    // pumps poll nothing instead of re-attaching.
    let calls_before = state.borrow().attach_calls;
    for _ in 0..8 {
        link.pump();
        link.drain_events();
    }
    assert_eq!(state.borrow().attach_calls, calls_before, "no re-attach");
}
