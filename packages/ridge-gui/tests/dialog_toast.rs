//! Dialog/toast evidence (CHG-180, acceptance `dialog_toast`): the
//! alert/confirm state machine (request → settle → consume-once answer,
//! Esc = cancel) and the toast queue (push, expiry at the 3 s window,
//! tick pruning). Pure model — deterministic (`-- --test-threads=1`).

use ridge_gui::dialog_toast::{alive, DialogState, Toast, ToastKind, Toasts, TOAST_MS};

#[test]
fn dialog_state_machine_settles_and_consumes_once() {
    let mut dialog = DialogState::default();
    assert!(!dialog.open());
    dialog.confirm("remove host?");
    assert!(dialog.open());
    assert!(dialog.pending.as_ref().expect("pending").confirm);
    dialog.settle(true);
    assert!(!dialog.open());
    assert_eq!(dialog.result, Some(true), "answer readable after settle");
    assert_eq!(dialog.result.take(), Some(true), "consumed once");
    assert_eq!(dialog.result, None, "no stale answer for the next request");

    // Alert: OK-only requests settle the same way.
    dialog.alert("saved");
    assert!(!dialog.pending.as_ref().expect("pending").confirm);
    dialog.settle(false);
    assert_eq!(dialog.result, Some(false));
}

#[test]
fn toast_queue_expires_after_the_window() {
    let mut toasts = Toasts::default();
    assert!(toasts.items.is_empty());
    toasts.push(ToastKind::Success, "done", 1000);
    toasts.push(ToastKind::Error, "boom", 1000);
    assert_eq!(toasts.items.len(), 2);
    // Alive inside the window, gone after it.
    assert!(alive(&toasts.items[0], 1000 + TOAST_MS - 1));
    assert!(!alive(&toasts.items[0], 1000 + TOAST_MS));
    toasts.tick(1000 + TOAST_MS - 1);
    assert_eq!(toasts.items.len(), 2, "still inside the window");
    toasts.tick(1000 + TOAST_MS);
    assert!(toasts.items.is_empty(), "expiry prunes the queue");
    // Kinds stay distinct for the renderer.
    let toast = Toast {
        message: "x".into(),
        kind: ToastKind::Info,
        expires_at_ms: 0,
    };
    assert_eq!(toast.kind, ToastKind::Info);
}
