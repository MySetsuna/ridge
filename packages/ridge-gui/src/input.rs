//! egui input events -> terminal PTY bytes (CHG-144).
//!
//! Translation uses the ridge-term input encoder (the same algorithm the web
//! terminal ran). Input ownership is explicit: one translator per pane view,
//! and switching panes clears pending input and the IME anchor so stale
//! preedit/bytes can never leak into another pane. IME preedit stays local;
//! a commit produces exactly one byte batch.

use eframe::egui;

/// Mobile input mode state machine (goal §五): scroll is the default;
/// explicit selection and mouse modes are mutually exclusive — entering
/// selection disables scroll gestures, entering mouse mode selects nothing,
/// and each mode switch drops the previous mode's gestures.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TouchMode {
    Scroll,
    Select,
    Mouse,
}

impl Default for TouchMode {
    fn default() -> Self {
        TouchMode::Scroll
    }
}

#[derive(Default)]
pub struct TouchModes {
    mode: TouchMode,
}

impl TouchModes {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mode(&self) -> TouchMode {
        self.mode
    }

    /// Scroll gestures apply only in Scroll mode.
    pub fn scroll_enabled(&self) -> bool {
        self.mode == TouchMode::Scroll
    }

    /// Explicit selection: disables scrolling until the mode changes.
    pub fn begin_selection(&mut self) {
        self.mode = TouchMode::Select;
    }

    /// Mouse mode: no selection semantics; the wheel drives history.
    pub fn begin_mouse(&mut self) {
        self.mode = TouchMode::Mouse;
    }

    /// Back to the default scroll mode.
    pub fn end_explicit(&mut self) {
        self.mode = TouchMode::Scroll;
    }
}
use ridge_term::input::{encode, encode_mouse, wrap_paste, KeyEvent};
use ridge_term::term::modes::Modes;

/// What a single egui event means for the PTY stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputOutcome {
    /// Nothing to send and nothing to show.
    Ignored,
    /// Bytes to write to the pane's stdin (ordered, never dropped silently).
    Bytes(Vec<u8>),
    /// Local preedit changed (draw it; do NOT send).
    Preedit,
}

pub struct InputTranslator {
    preedit: String,
}

impl InputTranslator {
    pub fn new() -> Self {
        Self {
            preedit: String::new(),
        }
    }

    /// Current local IME preedit (empty when none).
    pub fn preedit(&self) -> &str {
        &self.preedit
    }

    /// Pane switch: drop the IME anchor and any preedit so neither can
    /// follow the user into the next pane.
    pub fn reset(&mut self) {
        self.preedit.clear();
    }

    /// Translate one egui event into PTY bytes using the shared encoder.
    pub fn on_event(&mut self, event: &egui::Event, modes: &Modes) -> InputOutcome {
        match event {
            egui::Event::Text(text) => InputOutcome::Bytes(text.as_bytes().to_vec()),
            egui::Event::Paste(text) => {
                InputOutcome::Bytes(wrap_paste(text, modes.bracketed_paste))
            }
            egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => {
                // Plain letters arrive via `Event::Text` and must not
                // double-send; letters only translate here as control chords.
                let name = if modifiers.ctrl || modifiers.command || modifiers.alt {
                    letter_name(*key).or_else(|| key_name(*key))
                } else {
                    key_name(*key)
                };
                let Some(name) = name else {
                    return InputOutcome::Ignored;
                };
                let result = encode(
                    &KeyEvent {
                        key: name.to_string(),
                        ctrl: modifiers.ctrl || modifiers.command,
                        alt: modifiers.alt,
                        shift: modifiers.shift,
                        meta: modifiers.command,
                    },
                    modes,
                );
                if result.consumed && !result.bytes.is_empty() {
                    InputOutcome::Bytes(result.bytes)
                } else {
                    InputOutcome::Ignored
                }
            }
            egui::Event::Ime(egui::ImeEvent::Preedit { text, .. }) => {
                self.preedit = text.clone();
                InputOutcome::Preedit
            }
            egui::Event::Ime(egui::ImeEvent::Commit(text)) => {
                // Commit exactly once: the preedit anchor dies here.
                self.preedit.clear();
                if text.is_empty() {
                    InputOutcome::Ignored
                } else {
                    InputOutcome::Bytes(text.as_bytes().to_vec())
                }
            }
            _ => InputOutcome::Ignored,
        }
    }
}

/// egui named keys -> terminal key names (letters handled via `Event::Text`,
/// except when Ctrl/Meta turns them into control chords).
fn key_name(key: egui::Key) -> Option<&'static str> {
    Some(match key {
        egui::Key::Enter => "Enter",
        egui::Key::Backspace => "Backspace",
        egui::Key::Tab => "Tab",
        egui::Key::Escape => "Escape",
        egui::Key::ArrowUp => "ArrowUp",
        egui::Key::ArrowDown => "ArrowDown",
        egui::Key::ArrowLeft => "ArrowLeft",
        egui::Key::ArrowRight => "ArrowRight",
        egui::Key::Home => "Home",
        egui::Key::End => "End",
        egui::Key::PageUp => "PageUp",
        egui::Key::PageDown => "PageDown",
        egui::Key::Insert => "Insert",
        egui::Key::Delete => "Delete",
        egui::Key::F1 => "F1",
        egui::Key::F2 => "F2",
        egui::Key::F3 => "F3",
        egui::Key::F4 => "F4",
        egui::Key::F5 => "F5",
        egui::Key::F6 => "F6",
        egui::Key::F7 => "F7",
        egui::Key::F8 => "F8",
        egui::Key::F9 => "F9",
        egui::Key::F10 => "F10",
        egui::Key::F11 => "F11",
        egui::Key::F12 => "F12",
        // Control chords from letter keys (Ctrl+C, Ctrl+Shift+...). Plain
        // letters arrive as `Event::Text` and must not double-send here.
        _ => return None,
    })
}

fn letter_name(key: egui::Key) -> Option<&'static str> {
    if key < egui::Key::A || key > egui::Key::Z {
        return None;
    }
    let offset = key as usize - egui::Key::A as usize;
    Some(match offset {
            0 => "a",
            1 => "b",
            2 => "c",
            3 => "d",
            4 => "e",
            5 => "f",
            6 => "g",
            7 => "h",
            8 => "i",
            9 => "j",
            10 => "k",
            11 => "l",
            12 => "m",
            13 => "n",
            14 => "o",
            15 => "p",
            16 => "q",
            17 => "r",
            18 => "s",
            19 => "t",
            20 => "u",
            21 => "v",
            22 => "w",
            23 => "x",
            24 => "y",
            _ => "z",
        })
}

// ── PTY mouse reporting + focus events (CHG-183) ──────────────────────

/// One mouse gesture at pane-local CSS px (the report seam).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MouseGesture {
    /// 0 left, 1 middle, 2 right, 64 wheel up, 65 wheel down.
    pub button: u8,
    /// 0 press, 1 release, 2 motion.
    pub action: u8,
    pub x: f32,
    pub y: f32,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

/// Outcome of routing one gesture.
#[derive(Debug, PartialEq)]
pub enum MouseOutcome {
    /// The terminal claims the mouse: these bytes go to the PTY (an empty
    /// vector means the encoder suppressed the event — x10 releases).
    Bytes(Vec<u8>),
    /// Unclaimed: the UI keeps selection / history-scroll semantics.
    Local,
}

/// Does any mouse-reporting mode claim pointer events?
pub fn mouse_claimed(modes: &Modes) -> bool {
    modes.mouse_x10
        || modes.mouse_normal
        || modes.mouse_button_event
        || modes.mouse_any_event
}

/// Route one gesture: claimed modes encode to PTY bytes through the core
/// `encode_mouse` (SGR / urxvt / UTF-8 / X10); unclaimed keeps local
/// semantics. Cell coordinates reuse the selection grid mapping.
pub fn mouse_route(
    gesture: &MouseGesture,
    modes: &Modes,
    cell_w: f32,
    cell_h: f32,
    rows: usize,
    cols: usize,
) -> MouseOutcome {
    if !mouse_claimed(modes) {
        return MouseOutcome::Local;
    }
    let pos = crate::selection::SelectionState::cell_at(
        gesture.x, gesture.y, cell_w, cell_h, rows, cols,
    );
    let input = ridge_term::input::MouseInput {
        btn: gesture.button,
        row: pos.row,
        col: pos.col,
        action: gesture.action,
        shift: gesture.shift,
        ctrl: gesture.ctrl,
        alt: gesture.alt,
    };
    MouseOutcome::Bytes(encode_mouse(input, modes))
}

/// VT focus sequences (`?1004`): `CSI I` on focus-in, `CSI O` on
/// focus-out — the contract documented on `modes.mouse_focus`.
pub fn focus_bytes(modes: &Modes, focused: bool) -> Option<Vec<u8>> {
    if modes.mouse_focus {
        Some(if focused {
            b"\x1b[I".to_vec()
        } else {
            b"\x1b[O".to_vec()
        })
    } else {
        None
    }
}

/// Snapshot of one frame's pointer state for report routing (pure seam:
/// the GUI fills this from egui input; tests construct it directly).
#[derive(Clone, Debug, PartialEq)]
pub struct PointerSnapshot {
    /// Pane-local CSS position; `None` = pointer outside the pane.
    pub pos: Option<(f32, f32)>,
    /// Pointer delta this frame (CSS px).
    pub delta: (f32, f32),
    /// Pressed this frame: left, middle, right.
    pub pressed: [bool; 3],
    /// Released this frame: left, middle, right.
    pub released: [bool; 3],
    /// Currently held button code (0/1/2), if any.
    pub held: Option<u8>,
    /// Wheel delta (positive = up).
    pub wheel: f32,
    /// The pointer was cancelled mid-hold (CHG-191: PointerGone).
    pub cancelled: bool,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

/// Derive this frame's reportable gestures: wheel, presses, motion, then
/// releases (natural VT ordering). Motion carries the held button — or 3
/// (hover) so `?1003` any-event apps see pointer travel.
pub fn report_gestures(snapshot: &PointerSnapshot) -> Vec<MouseGesture> {
    // A cancelled pointer force-releases its held button and nothing else
    // (CHG-191): no motion from a vanished pointer.
    if let Some(release) = snapshot.cancel_release() {
        return vec![release];
    }
    let mut out = Vec::new();
    let Some((x, y)) = snapshot.pos else {
        return out;
    };
    let gesture = |button: u8, action: u8| MouseGesture {
        button,
        action,
        x,
        y,
        shift: snapshot.shift,
        ctrl: snapshot.ctrl,
        alt: snapshot.alt,
    };
    if snapshot.wheel.abs() > 0.5 {
        out.push(gesture(if snapshot.wheel > 0.0 { 64 } else { 65 }, 0));
    }
    for (index, code) in [(0usize, 0u8), (1, 1), (2, 2)] {
        if snapshot.pressed[index] {
            out.push(gesture(code, 0));
        }
    }
    if snapshot.delta.0.abs() > 0.5 || snapshot.delta.1.abs() > 0.5 {
        out.push(gesture(snapshot.held.unwrap_or(3), 2));
    }
    for (index, code) in [(0usize, 0u8), (1, 1), (2, 2)] {
        if snapshot.released[index] {
            out.push(gesture(code, 1));
        }
    }
    out
}

// ── Capability recovery seams (CHG-186) ───────────────────────────────

/// The private-mode reset sequence for the TUI crash rescue (Ctrl+Shift+R):
/// clears mouse capture, focus reporting and bracketed paste in the LOCAL
/// parser state only — fed into `Terminal::feed`, never written to the PTY.
pub const RESET_INPUT_MODES: &[u8] = b"\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1006l\x1b[?1015l\x1b[?1004l\x1b[?2004l";

/// Alternate-scroll wheel (xterm `?1007` semantics): on the alt screen
/// with no mouse claim the wheel speaks arrow keys (three per notch,
/// DECKM-aware through the core encoder); claimed wheels report as mouse,
/// primary-screen wheels page the history locally.
pub fn alt_scroll_bytes(
    wheel: f32,
    alt_screen: bool,
    claimed: bool,
    modes: &Modes,
) -> Option<Vec<u8>> {
    if claimed || !alt_screen || wheel.abs() < 0.5 {
        return None;
    }
    let key = if wheel > 0.0 { "ArrowUp" } else { "ArrowDown" };
    let mut out = Vec::new();
    for _ in 0..3 {
        let result = encode(
            &KeyEvent {
                key: key.to_string(),
                ctrl: false,
                alt: false,
                shift: false,
                meta: false,
            },
            modes,
        );
        out.extend_from_slice(&result.bytes);
    }
    Some(out)
}

impl PointerSnapshot {
    /// Synthesize the release for a cancelled pointer (CHG-191): when the
    /// pointer vanished mid-hold the app never sees `button_released`,
    /// so the held button would stay stuck down in TUI mouse reporting —
    /// the old manager's pointerCancelListener force-released it.
    pub fn cancel_release(&self) -> Option<MouseGesture> {
        if !self.cancelled {
            return None;
        }
        let button = self.held?;
        let (x, y) = self.pos.unwrap_or((0.0, 0.0));
        Some(MouseGesture {
            button,
            action: 1,
            x,
            y,
            shift: self.shift,
            ctrl: self.ctrl,
            alt: self.alt,
        })
    }
}
