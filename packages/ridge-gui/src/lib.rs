//! Ridge GUI presentation client (Rust+egui skeleton, CHG-142).
//!
//! The UI is a pure client of the shared [`ridge_client::HostLink`]: single
//! event writer per frame, bounded drains, commands with explicit ids, no
//! blocking I/O on the GUI thread and no whole-history clones. Terminal
//! rasterization lands with the ridge-term vertical loop; this skeleton shows
//! live Host state only and never fakes a terminal.

pub mod app;
#[cfg(not(target_arch = "wasm32"))]
pub mod commune_panel;
#[cfg(not(target_arch = "wasm32"))]
pub mod commune_history;
#[cfg(not(target_arch = "wasm32"))]
pub mod commune_topology;
pub mod diff_view;
pub mod diff_engine;
pub mod editor;
pub mod editor_recovery;
pub mod editor_tabs;
#[cfg(not(target_arch = "wasm32"))]
pub mod explorer;
#[cfg(not(target_arch = "wasm32"))]
pub mod explorer_ops;
pub mod quick_open;
#[cfg(not(target_arch = "wasm32"))]
pub mod git_panel;
pub mod git_graph;
pub mod git_menus;
#[cfg(not(target_arch = "wasm32"))]
pub mod search_service;
#[cfg(not(target_arch = "wasm32"))]
pub mod search_view;
pub mod markdown_view;
pub mod mermaid_view;
pub mod input;
pub mod i18n;
pub mod i18n_catalog;
pub mod search_bar;
pub mod selection;
pub mod settings;
pub mod settings_panel;
pub mod custom_theme_modal;
pub mod theme_model;
pub mod term_view;
pub mod test_support;
pub mod titlebar;
pub mod workspace;
pub mod mobile;
pub mod dialog_toast;
pub mod ui_kit;
pub mod lucide_icons;
#[cfg(not(target_arch = "wasm32"))]
pub mod pane_pills;
#[cfg(not(target_arch = "wasm32"))]
pub mod hosts_panel;
#[cfg(not(target_arch = "wasm32"))]
pub mod cloud_panel;
pub mod workspace_manager;
pub mod workspace_sidebar;
pub mod workspace_tabs;
#[cfg(target_arch = "wasm32")]
pub mod web;
pub use app::RidgeApp;
