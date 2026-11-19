//! Ridge GUI presentation client (Rust+egui skeleton, CHG-142).
//!
//! The UI is a pure client of the shared [`ridge_client::HostLink`]: single
//! event writer per frame, bounded drains, commands with explicit ids, no
//! blocking I/O on the GUI thread and no whole-history clones. Terminal
//! rasterization lands with the ridge-term vertical loop; this skeleton shows
//! live Host state only and never fakes a terminal.

pub mod app;
pub mod commune_panel;
pub mod diff_view;
pub mod editor;
pub mod editor_tabs;
pub mod git_panel;
pub mod markdown_view;
pub mod input;
pub mod search_bar;
pub mod selection;
pub mod settings;
pub mod term_view;
pub mod workspace;
pub use app::RidgeApp;
