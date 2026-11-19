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
use ridge_term::input::{encode, wrap_paste, KeyEvent};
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
            egui::Event::Paste(text) => InputOutcome::Bytes(wrap_paste(text, true)),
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
