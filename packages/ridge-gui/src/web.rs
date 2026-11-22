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
        // CHG-198: the wasm HostLink slice - ?kernel=<url>&token=<tok>
        // builds the real fetch transport; anything else stays honestly
        // disconnected.
        let link_params = window
            .location()
            .search()
            .ok()
            .and_then(|search| link_params_from(&search));
        let runner = eframe::WebRunner::new();
        let start = runner.start(
            canvas,
            options,
            Box::new(move |_cc| {
                let link: Box<dyn ridge_client::transport::LinkPort> = match &link_params {
                    Some((base, token)) => Box::new(ridge_client::transport::CoopLink::new(
                        ridge_client::transport::FetchKernelTransport {
                            base: base.clone(),
                            token: token.clone(),
                        },
                    )),
                    None => Box::new(ridge_client::DisconnectedLink),
                };
                Ok(Box::new(crate::RidgeApp::new(link)) as Box<dyn eframe::App>)
            }),
        );
        if let Err(error) = start.await {
            eprintln!("eframe web start failed: {error:?}");
        }
    });
}


/// Parse the kernel endpoint and token out of the page query
/// (`?kernel=<url>&token=<tok>`, CHG-198).
pub fn link_params_from(search: &str) -> Option<(String, String)> {
    let mut base = None;
    let mut token = String::new();
    for pair in search.trim_start_matches('?').split('&') {
        let mut parts = pair.splitn(2, '=');
        let key = parts.next().unwrap_or_default();
        let value = parts.next().unwrap_or_default();
        if value.is_empty() {
            continue;
        }
        match key {
            "kernel" => base = Some(value.to_string()),
            "token" => token = value.to_string(),
            _ => {}
        }
    }
    Some((base?, token))
}

/// Tiny liveness export for the offline shell probe (CHG-166): proves the
/// wasm bundle runs from the cached shell with no network at all.
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn ridge_web_ping() -> String {
    "PONG".into()
}

/// Browser smoke (CHG-164): runs the cooperative web transport through the
/// full two-marker host story SYNCHRONOUSLY (one fetch per pump) and
/// returns a verdict line for the page/test to assert. This exercises the
/// real browser fetch adapter against a real kernel.
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn ridge_web_smoke(kernel: String, token: String, cwd: String) -> String {
    use ridge_client::events::{HostCommand, HostEvent};
    use ridge_client::ids::{CommandId, PaneId, PaneKey, WorkspaceId};
    use ridge_client::transport::{CoopLink, FetchKernelTransport, LinkPort};
    let mut link = CoopLink::new(FetchKernelTransport {
        base: kernel,
        token,
    });
    let mut epoch = String::new();
    let mut output = Vec::new();
    let mut errors = String::new();
    let workspace = WorkspaceId::new();
    let pane = PaneId::new();
    let key = PaneKey::new(workspace, pane);
    let deadline = js_sys::Date::now() + 85_000.0;
    let mut spawned = false;
    let mut sent = false;
    let mut marker = false;
    loop {
        link.pump();
        for event in link.drain_events() {
            match event {
                HostEvent::Connected { runtime_epoch } => {
                    epoch = runtime_epoch.to_string();
                    let _ = link.send(HostCommand::SpawnTerminal {
                        id: CommandId(1),
                        workspace,
                        pane,
                        entry: "dashboard".into(),
                        cwd: cwd.clone(),
                    });
                    spawned = true;
                }
                HostEvent::PaneReady { .. } if !sent => {
                    // Cross-shell probe: cmd runs `set /a`, pwsh/sh run the
                    // arithmetic subexpression; each prints exactly 3033 and
                    // the echoed input never contains the result text.
                    let _ = link.send(HostCommand::WriteStdin {
                        id: CommandId(2),
                        pane: key,
                        bytes: b"set /a 3000+33\r\necho $((3000+33))\r\n".to_vec(),
                    });
                    sent = true;
                }
                HostEvent::Output { bytes, .. } => output.extend_from_slice(&bytes),
                HostEvent::CommandFinished { ok: false, error, .. } => {
                    errors.push_str(&error.unwrap_or_default());
                    errors.push(';');
                }
                _ => {}
            }
        }
        if strip_ansi(&output).windows(6).any(|w| w == b"\n3033\n") {
            marker = true;
            break;
        }
        if js_sys::Date::now() > deadline {
            break;
        }
    }
    if spawned && sent && marker {
        format!("SMOKE PASS: connected epoch={epoch} marker=3033")
    } else {
        format!(
            "SMOKE FAIL: spawned={spawned} sent={sent} marker={marker} errors={errors} out={:?}",
            String::from_utf8_lossy(&output)
        )
    }
}

/// ANSI/OSC-stripped bytes with bare `\n` line ends. The marker matches a
/// whole line in this cleaned stream, so the echoed input (whose arithmetic
/// text never contains the result) cannot false-positive, and color codes
/// or soft wraps around the prompt cannot hide the real result line.
fn strip_ansi(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        match input[i] {
            0x1b => {
                i += 1;
                if i < input.len() && input[i] == b'[' {
                    i += 1;
                    while i < input.len() && !matches!(input[i], 0x40..=0x7e) {
                        i += 1;
                    }
                    i += 1;
                } else if i < input.len() && input[i] == b']' {
                    while i < input.len() && input[i] != 0x07 {
                        i += 1;
                    }
                    i += 1;
                }
            }
            b'\r' | 0x07 => i += 1,
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }
    out
}
