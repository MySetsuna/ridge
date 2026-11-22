//! Ridge native thin entry (CHG-142).
//!
//! Two modes, one shared client stack:
//! * `ridge-gui --self-check` — headless Host connection probe: boots a real
//!   isolated kernel, connects through `ridge_client::HostLink`, runs the
//!   marker scenario and prints one JSON evidence line (no window, no mock).
//! * `ridge-gui` — the egui/eframe window (wgpu 30 stack) showing live Host
//!   state through the same HostLink.

use std::process::ExitCode;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> ExitCode {
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::args().any(|arg| arg == "--self-check") {
        return run_self_check();
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        return run_gui();
    }
    #[cfg(target_arch = "wasm32")]
    {
        ridge_gui::web::start();
        ExitCode::SUCCESS
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn run_self_check() -> ExitCode {
    match ridge_client::probe::self_check() {
        Ok(report) => {
            let line = serde_json::json!({
                "selfCheck": "PASS",
                "runtimeEpoch": report.runtime_epoch,
                "markerSeen": report.marker_seen,
                "outputBytes": report.output_bytes,
                "resizeObserved": report.resize_observed,
                "paneAliveAfterDetach": report.pane_alive_after_detach,
                "paneGoneAfterDestroy": report.pane_gone_after_destroy,
                "eventOrder": report.event_order,
            });
            println!("{line}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("selfCheck FAILED: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn run_gui() -> ExitCode {
    // Skeleton wiring: an in-process kernel + the shared HostLink. Kernel
    // state stays in an isolated temp dir while the terminal sandbox covers
    // the user's working directory (CHG-168: spawn cwd must live inside the
    // kernel FS root or every pane is rejected as outside the sandbox).
    // Shared-runtime discovery/attach replaces this in the runtime-
    // continuity rounds; detach semantics are already the default.
    // CHG-200: stable kernel state dir (random temp lost all state per
    // launch) and the resolved workspace root (default cwd wins).
    let data_dir = ridge_gui::app::settings_dir().join("data");
    let current = std::env::current_dir()
        .unwrap_or_else(|_| std::env::temp_dir())
        .display()
        .to_string();
    let settings = ridge_gui::app::load_settings();
    let fs_root = std::path::PathBuf::from(ridge_gui::app::resolve_fs_root(
        &settings.default_cwd,
        &current,
    ));
    let root_str = fs_root.display().to_string();
    let kernel = match ridge_client::probe::boot_inprocess_roots(data_dir, fs_root) {
        Ok(kernel) => kernel,
        Err(error) => {
            eprintln!("kernel boot failed: {error}");
            return ExitCode::FAILURE;
        }
    };
    let link = match ridge_client::HostLink::connect(kernel.endpoint.clone()) {
        Ok(link) => link,
        Err(error) => {
            eprintln!("host link connect failed: {error}");
            return ExitCode::FAILURE;
        }
    };

    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        // Headless window (CHG-172): no OS chrome — the custom titlebar
        // owns dragging and window controls.
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([960.0, 640.0])
            .with_decorations(false),
        ..Default::default()
    };
    let result = eframe::run_native(
        "Ridge",
        options,
        Box::new(move |_cc| {
            let mut app = ridge_gui::RidgeApp::new(
                link,
                kernel.endpoint.clone(),
                root_str.clone(),
            );
            // The window-builder closure is dropped right after this call;
            // the kernel guard must live inside the app or every pane dies.
            app.keep_alive(Box::new(kernel));
            Ok(Box::new(app) as Box<dyn eframe::App>)
        }),
    );
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("eframe error: {error}");
            ExitCode::FAILURE
        }
    }
}

// Web entry (CHG-157): the same egui shell over eframe's web runner with a
// disconnected HostLink — the browser transport lands in the follow-up
// slice. Honest disconnected state, never a mocked connection.
#[cfg(target_arch = "wasm32")]
fn main() {
    ridge_gui::web::start();
}
