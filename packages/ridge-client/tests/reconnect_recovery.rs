//! Link recovery evidence (CHG-165, acceptance `link-recovery`).
//!
//! A transport failure during live streaming is not pane death: the watch
//! re-attaches a lease on the SAME identity, resuming exactly after the
//! newest frame it saw (no loss, no replay), and only an exhausted recovery
//! or a refused attach ends the session with one PaneClosed + Fault. The
//! transport is an in-memory script, so the run is deterministic without a
//! real kernel. Deterministic: `-- --test-threads=1`.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use ridge_client::events::{HostCommand, HostEvent};
use ridge_client::ids::{CommandId, PaneId, PaneKey, WorkspaceId};
use ridge_client::transport::{CoopLink, KernelTransport, PollOutcome};
use serde_json::Value;
use uuid::Uuid;

#[derive(Default)]
struct Script {
    /// Scripted poll outcomes; `None` entries are transport failures.
    polls: VecDeque<Option<PollOutcome>>,
    /// Scripted attach outcomes (true = lease granted).
    attaches: VecDeque<bool>,
    attach_after_seq: Vec<Option<u64>>,
    creates: usize,
}

struct ScriptedTransport {
    state: Rc<RefCell<Script>>,
}

impl KernelTransport for ScriptedTransport {
    fn status_epoch(&self) -> Result<String, String> {
        Ok("epoch-link-recovery".into())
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

    fn attach(&self, _pane: &PaneKey, after_seq: Option<u64>) -> Result<Uuid, String> {
        let mut state = self.state.borrow_mut();
        state.attach_after_seq.push(after_seq);
        let granted = state.attaches.pop_front().unwrap_or(true);
        if granted {
            Ok(Uuid::new_v4())
        } else {
            Err("attach refused".into())
        }
    }

    fn poll_output(
        &self,
        _pane: &PaneKey,
        _lease: Uuid,
        _timeout_ms: u64,
        _max_frames: usize,
    ) -> Result<PollOutcome, String> {
        match self.state.borrow_mut().polls.pop_front() {
            Some(Some(outcome)) => Ok(outcome),
            Some(None) => Err("transport blip".into()),
            None => Ok(PollOutcome::Timeout),
        }
    }
}

fn drive_until(
    link: &mut CoopLink<ScriptedTransport>,
    mut want: impl FnMut(&[HostEvent]) -> bool,
) -> Vec<HostEvent> {
    let mut seen = Vec::new();
    for _ in 0..128 {
        link.pump();
        seen.extend(link.drain_events());
        if want(&seen) {
            return seen;
        }
    }
    panic!("link never reached the expected state; events={seen:?}");
}

fn spawn(link: &mut CoopLink<ScriptedTransport>) -> (WorkspaceId, PaneId, PaneKey) {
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
    (workspace, pane, key)
}

#[test]
fn recovery_resumes_exactly_after_the_newest_seen_frame() {
    let state = Rc::new(RefCell::new(Script {
        polls: VecDeque::from([
            Some(PollOutcome::Data {
                bytes: b"one".to_vec(),
                latest_seq: Some(7),
            }),
            None,
            None,
            Some(PollOutcome::Data {
                bytes: b"two".to_vec(),
                latest_seq: Some(9),
            }),
        ]),
        // Create-attach plus one grant per recovery (further calls default
        // to granted).
        attaches: VecDeque::from([true, true]),
        ..Script::default()
    }));
    let mut link = CoopLink::new(ScriptedTransport {
        state: state.clone(),
    });
    spawn(&mut link);
    let events = drive_until(&mut link, |events| {
        events
            .iter()
            .filter(|event| matches!(event, HostEvent::Output { .. }))
            .count()
            >= 2
    });
    // The stream resumed without closing the session view.
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, HostEvent::PaneClosed { .. })),
        "{events:?}"
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, HostEvent::Fault { .. })),
        "{events:?}"
    );
    let state = state.borrow();
    assert_eq!(state.creates, 1, "recovery must not re-create");
    assert_eq!(
        state.attach_after_seq,
        vec![None, Some(7), Some(7)],
        "fresh attach starts clean; each of the two blips resumes after seq 7"
    );
}

#[test]
fn exhausted_recovery_ends_the_session_loudly_once() {
    let state = Rc::new(RefCell::new(Script {
        polls: VecDeque::from([None]),
        // Every re-attach is refused (the pane is truly gone).
        attaches: VecDeque::from([true, false, false, false, false]),
        ..Script::default()
    }));
    let mut link = CoopLink::new(ScriptedTransport {
        state: state.clone(),
    });
    spawn(&mut link);
    let events = drive_until(&mut link, |events| {
        events
            .iter()
            .any(|event| matches!(event, HostEvent::PaneClosed { .. }))
    });
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(event, HostEvent::PaneClosed { .. }))
            .count(),
        1,
        "exactly one close"
    );
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(event, HostEvent::Fault { .. }))
            .count(),
        1,
        "exactly one fault"
    );
    let state = state.borrow();
    assert_eq!(state.creates, 1, "failure must not spawn duplicates");
    assert_eq!(
        state.attach_after_seq.len(),
        4,
        "one create-attach plus three bounded recovery attempts"
    );
}

#[test]
fn detach_during_recovery_stops_immediately() {
    let state = Rc::new(RefCell::new(Script {
        polls: VecDeque::from([None]),
        attaches: VecDeque::from([true, false, false, false, false]),
        ..Script::default()
    }));
    let mut link = CoopLink::new(ScriptedTransport {
        state: state.clone(),
    });
    spawn(&mut link);
    // Handshake, spawn, then the poll blip and one refused recovery attach.
    for _ in 0..4 {
        link.pump();
        link.drain_events();
    }
    assert_eq!(
        state.borrow().attach_after_seq.len(),
        2,
        "recovery is in flight after one refused re-attach"
    );
    link.send(HostCommand::Detach { id: CommandId(2) })
        .expect("queue detach");
    let events = drive_until(&mut link, |events| {
        events
            .iter()
            .any(|event| matches!(event, HostEvent::Detached { .. }))
    });
    assert!(events
        .iter()
        .any(|event| matches!(event, HostEvent::Detached { .. })));
    let calls_before = state.borrow().attach_after_seq.len();
    for _ in 0..8 {
        link.pump();
        link.drain_events();
    }
    assert_eq!(
        state.borrow().attach_after_seq.len(),
        calls_before,
        "no re-attach after detach"
    );
}
