//! Web entry glue (CHG-157 slice 1): boots the shared egui shell over
//! eframe's web runner. The HostLink starts in its honest disconnected state
//! — the browser transport (fetch/WebSocket HostLink) lands in the next
//! slice; nothing here pretends to be connected.

use wasm_bindgen::JsCast;

pub fn start() {
    let options = eframe::WebOptions::default();
    wasm_bindgen_futures::spawn_local(async move {
        let Some(window) = web_sys::window() else {
            return;
        };
        let Some(document) = window.document() else {
            return;
        };
        let Some(element) = document.get_element_by_id("ridge-canvas") else {
            return;
        };
        let Ok(canvas) = element.dyn_into::<web_sys::HtmlCanvasElement>() else {
            return;
        };
        let runner = eframe::WebRunner::new();
        let start = runner.start(
            canvas,
            options,
            Box::new(|_cc| {
                Ok(Box::new(crate::RidgeApp::new(
                    ridge_client::HostLink::disconnected(),
                )) as Box<dyn eframe::App>)
            }),
        );
        if let Err(error) = start.await {
            eprintln!("eframe web start failed: {error:?}");
        }
    });
}
