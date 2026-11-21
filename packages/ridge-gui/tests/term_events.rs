//! Terminal-capability evidence (CHG-186, acceptance `term_events`):
//! kernel-event routing (title / cwd / bell with CJK and Windows-path
//! normalization), bracketed-paste gating, core word/line selection,
//! alt-screen wheel arrows and the TUI mode rescue. Deterministic:
//! `-- --test-threads=1`.

use ridge_gui::app::normalize_cwd;
use ridge_gui::input::{alt_scroll_bytes, InputTranslator, RESET_INPUT_MODES};
use ridge_term::input::encode;
use ridge_term::input::KeyEvent;
use ridge_term::selection::Selection;
use ridge_term::term::modes::Modes;
use ridge_term::term::terminal::KernelEvent;
use ridge_term::term::Terminal;

#[test]
fn cwd_normalization_is_os_and_language_correct() {
    // Windows drive through a file:// host — the old JS-layer duty, redone.
    assert_eq!(normalize_cwd("file://machine/C:/用户/项目"), "C:/用户/项目");
    assert_eq!(normalize_cwd("file:///C:/code/wind"), "C:/code/wind");
    // POSIX paths survive intact, CJK included.
    assert_eq!(normalize_cwd("file:///home/用户/src"), "/home/用户/src");
    assert_eq!(normalize_cwd("file://host/home/x"), "/home/x");
    // Plain paths pass through untouched.
    assert_eq!(normalize_cwd(r"C:\code\wind"), r"C:\code\wind");
    assert_eq!(normalize_cwd("/home/用户"), "/home/用户");
}

#[test]
fn kernel_events_drain_title_cwd_and_bell() {
    let mut terminal = Terminal::new(4, 40, 100);
    terminal.feed("\x1b]0;我的标题\x07".as_bytes());
    terminal.feed("\x1b]7;file://machine/C:/用户/项目\x07".as_bytes());
    terminal.feed(b"\x07");
    let events = terminal.take_pending_events();
    assert_eq!(events.len(), 3, "three semantic events: {events:?}");
    assert!(matches!(&events[0], KernelEvent::TitleChanged(title) if title == "我的标题"));
    assert!(matches!(&events[1], KernelEvent::CwdChanged(cwd) if cwd.contains("用户")));
    assert!(matches!(&events[2], KernelEvent::Bell));
}

#[test]
fn bracketed_paste_follows_the_mode() {
    let mut translator = InputTranslator::new();
    let mut modes = Modes::default();
    let event = eframe::egui::Event::Paste("中文\n第二行".to_string());
    // Unwrapped: logical newlines become CR, CJK bytes untouched.
    match translator.on_event(&event, &modes) {
        ridge_gui::input::InputOutcome::Bytes(bytes) => {
            assert_eq!(bytes, "中文\r第二行".as_bytes());
        }
        other => panic!("expected bytes, got {other:?}"),
    }
    // Wrapped: bracketed markers around the payload.
    modes.bracketed_paste = true;
    match translator.on_event(&event, &modes) {
        ridge_gui::input::InputOutcome::Bytes(bytes) => {
            assert_eq!(
                bytes,
                "\x1b[200~中文\n第二行\x1b[201~".as_bytes(),
                "bracketed paste keeps the raw payload"
            );
        }
        other => panic!("expected bytes, got {other:?}"),
    }
}

#[test]
fn alt_screen_wheel_speaks_arrow_keys() {
    let modes = Modes::default();
    // Alt screen, unclaimed: three arrows per notch (DECKM-aware).
    let up = alt_scroll_bytes(1.0, true, false, &modes).expect("alt wheel up");
    assert_eq!(up, b"\x1b[A\x1b[A\x1b[A".to_vec());
    let down = alt_scroll_bytes(-1.0, true, false, &modes).expect("alt wheel down");
    assert_eq!(down, b"\x1b[B\x1b[B\x1b[B".to_vec());
    // Application cursor keys (DECKM) pass through the core encoder.
    let mut app = Modes::default();
    app.app_cursor_keys = true;
    let up = alt_scroll_bytes(1.0, true, false, &app).expect("app wheel");
    assert_eq!(up, b"\x1bOA\x1bOA\x1bOA".to_vec());
    // Claimed wheels report as mouse instead; primary screens page locally.
    assert_eq!(alt_scroll_bytes(1.0, true, true, &modes), None);
    assert_eq!(alt_scroll_bytes(1.0, false, false, &modes), None);
    assert_eq!(alt_scroll_bytes(0.2, true, false, &modes), None);
}

#[test]
fn tui_rescue_resets_local_input_modes() {
    let mut terminal = Terminal::new(4, 40, 100);
    terminal.feed(b"\x1b[?1000h\x1b[?1002h\x1b[?2004h");
    // Tracking modes are mutually exclusive (xterm semantics): the last
    // enable wins.
    assert!(!terminal.modes().mouse_normal);
    assert!(terminal.modes().mouse_button_event);
    assert!(terminal.modes().bracketed_paste);
    // The rescue sequence feeds the LOCAL parser only.
    terminal.feed(RESET_INPUT_MODES);
    assert!(!terminal.modes().mouse_normal, "capture cleared");
    assert!(!terminal.modes().mouse_button_event, "drag reporting cleared");
    assert!(!terminal.modes().bracketed_paste, "paste gating cleared");
}

#[test]
fn core_selection_handles_words_and_lines_cjk() {
    let mut terminal = Terminal::new(3, 20, 10);
    terminal.feed("中文测试 abc".as_bytes());
    // Wide chars are two cells each: 中(0,1)文(2,3)测(4,5)试(6,7) sp(8)
    // a(9)b(10)c(11). Word at col 1 (inside 中) selects the whole CJK run
    // — the core treats wide continuation cells as word material.
    let mut selection = Selection::new();
    selection.select_word(&terminal, 0, 1);
    let range = selection.range_abs().expect("word range");
    assert_eq!(
        (range.start_col, range.end_col),
        (0, 8),
        "the CJK run selects as one word"
    );
    // Word at col 10 selects `abc`.
    let mut selection = Selection::new();
    selection.select_word(&terminal, 0, 10);
    let range = selection.range_abs().expect("ascii word range");
    assert_eq!((range.start_col, range.end_col), (9, 12));
    // Line selection covers the row; select-all covers the screen.
    let mut selection = Selection::new();
    selection.select_line(&terminal, 0);
    assert!(selection.range_abs().is_some());
    let mut selection = Selection::new();
    selection.select_all(&terminal);
    assert!(selection.range_abs().is_some());
}

#[test]
fn key_encoding_stays_mode_aware() {
    // DECKM: application cursor keys encode differently — the keyboard
    // protocol seam the GUI routes through.
    let mut modes = Modes::default();
    let normal = encode(
        &KeyEvent {
            key: "ArrowUp".into(),
            ctrl: false,
            alt: false,
            shift: false,
            meta: false,
        },
        &modes,
    );
    assert_eq!(normal.bytes, b"\x1b[A".to_vec());
    modes.app_cursor_keys = true;
    let app = encode(
        &KeyEvent {
            key: "ArrowUp".into(),
            ctrl: false,
            alt: false,
            shift: false,
            meta: false,
        },
        &modes,
    );
    assert_eq!(app.bytes, b"\x1bOA".to_vec());
}
