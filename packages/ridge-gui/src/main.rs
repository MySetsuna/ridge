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
    // Skeleton wiring: an isolated in-process kernel + the shared HostLink.
    // Shared-runtime discovery/attach (kernel surviving the UI) replaces this
    // in the runtime-continuity rounds; detach semantics are already the
    // default (dropping the link never destroys sessions).
    let root = std::env::temp_dir().join(format!("ridge-gui-skeleton-{}", uuid::Uuid::new_v4()));
    let kernel = match ridge_client::boot_inprocess(root) {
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
        viewport: eframe::egui::ViewportBuilder::default().with_inner_size([960.0, 640.0]),
        ..Default::default()
    };
    let result = eframe::run_native(
        "Ridge",
        options,
        Box::new(move |_cc| Ok(Box::new(ridge_gui::RidgeApp::new(
                link,
                kernel.endpoint.clone(),
            )) as Box<dyn eframe::App>)),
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
