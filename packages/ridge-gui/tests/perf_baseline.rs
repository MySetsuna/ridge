//! Performance baseline slice 1 (CHG-159, acceptance `perf-baseline`).
//!
//! Fixed machine / Consolas / DPR 1: measures the new stack — VT feed
//! throughput, composite frame times (1–2 panes at 100/1000/5000-line
//! content), HostLink command round-trip latency and pipeline construction
//! time — prints every number and archives them to
//! artifacts/perf-baseline.json. Assertions are deliberately generous
//! ceilings (flake-proof); the numbers are the evidence. Deterministic:
//! `-- --test-threads=1 --nocapture`.

use std::time::{Duration, Instant};

use ridge_client::events::{HostCommand, HostEvent};
use ridge_client::ids::{CommandId, PaneId, PaneKey, WorkspaceId};
use ridge_client::probe::boot_inprocess;
use ridge_client::HostLink;
use ridge_gui::term_view::{ensure_fonts, TermHost, TermView};
use ridge_term::term::Terminal;

const COLS: usize = 80;
const ROWS: usize = 24;
const CELL_W: f32 = 8.0;
const CELL_H: f32 = 16.0;

fn measure_feed(lines: usize) -> (f64, usize) {
    let mut terminal = Terminal::new(ROWS, COLS, 20000);
    let mut batch = Vec::new();
    for index in 0..lines {
        batch.extend_from_slice(format!("perf line {index:06} padding padding\r\n").as_bytes());
    }
    let started = Instant::now();
    terminal.feed(&batch);
    let seconds = started.elapsed().as_secs_f64();
    (seconds, batch.len())
}

fn build_host_and_panes(
    state: &egui_wgpu::RenderState,
    panes: usize,
) -> (std::rc::Rc<std::cell::RefCell<TermHost>>, Vec<TermView>) {
    let width = COLS as f32 * CELL_W * panes as f32;
    let host = TermHost::new(state, width, ROWS as f32 * CELL_H, 1.0).expect("host");
    let mut views = Vec::new();
    for index in 0..panes {
        views.push(
            TermView::new(
                &host,
                COLS,
                ROWS,
                CELL_W,
                CELL_H,
                (index as f32 * COLS as f32 * CELL_W, 0.0),
            )
            .expect("pane"),
        );
    }
    (host, views)
}

#[test]
fn perf_baseline_measures_the_new_stack() {
    let mut numbers = serde_json::Map::new();

    // ── VT feed throughput at three scales ─────────────────────────────
    for lines in [100usize, 1000, 5000] {
        let (seconds, bytes) = measure_feed(lines);
        let mb_per_s = (bytes as f64 / 1_048_576.0) / seconds.max(1e-6);
        let lines_per_s = lines as f64 / seconds.max(1e-6);
        println!("[perf] feed {lines} lines: {seconds:.4}s ({mb_per_s:.1} MB/s, {lines_per_s:.0} lines/s)");
        numbers.insert(
            format!("feed_{lines}_lines_per_s"),
            serde_json::json!(lines_per_s.round()),
        );
        assert!(mb_per_s > 1.0, "VT feed must exceed 1 MB/s (was {mb_per_s:.2})");
    }

    // ── GPU pipeline construction + composite frame times ─────────────
    ensure_fonts().expect("fonts");
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::default(),
        compatible_surface: None,
        force_fallback_adapter: true,
        ..Default::default()
    }))
    .expect("adapter");
    let (device, queue) = pollster::block_on(adapter.request_device(
        &wgpu::DeviceDescriptor {
            label: Some("perf-device"),
            ..Default::default()
        },
    ))
    .expect("device");
    let renderer = std::sync::Arc::new(eframe::egui::mutex::RwLock::new(
        egui_wgpu::Renderer::new(
            &device,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            egui_wgpu::RendererOptions::default(),
        ),
    ));
    let state = egui_wgpu::RenderState {
        adapter: adapter.clone(),
        #[cfg(not(target_arch = "wasm32"))]
        available_adapters: vec![],
        instance,
        device,
        queue,
        target_format: wgpu::TextureFormat::Rgba8UnormSrgb,
        renderer,
    };

    let construct_started = Instant::now();
    let (host, mut views) = build_host_and_panes(&state, 1);
    let construct_ms = construct_started.elapsed().as_secs_f64() * 1000.0;
    println!("[perf] pipeline construction (1 pane): {construct_ms:.1} ms");
    numbers.insert(
        "pipeline_construct_ms".into(),
        serde_json::json!(construct_ms.round()),
    );
    assert!(construct_ms < 30_000.0, "construction must stay bounded");

    for lines in [100usize, 1000, 5000] {
        let (host, mut views) = build_host_and_panes(&state, 1);
        let mut terminal_text = Vec::new();
        for index in 0..lines {
            terminal_text
                .extend_from_slice(format!("perf line {index:06} padding padding\r\n").as_bytes());
        }
        views[0].feed(&terminal_text);
        // Warm one frame, then measure a steady frame.
        host.borrow_mut().begin_frame();
        views[0].tick_at(1000.0);
        host.borrow_mut().end_frame();
        let started = Instant::now();
        host.borrow_mut().begin_frame();
        views[0].tick_at(1000.0);
        host.borrow_mut().end_frame();
        let frame_ms = started.elapsed().as_secs_f64() * 1000.0;
        let host_ms = host.borrow().last_frame_ms;
        println!(
            "[perf] composite 1 pane @ {lines} lines: {frame_ms:.2} ms wall, {host_ms:.2} ms host"
        );
        numbers.insert(
            format!("frame_1pane_{lines}ms"),
            serde_json::json!((frame_ms * 100.0).round() / 100.0),
        );
        assert!(frame_ms < 2_500.0, "1-pane frame must stay bounded");
    }

    // Two panes at 1000 lines each.
    {
        let (host, mut views) = build_host_and_panes(&state, 2);
        let mut text = Vec::new();
        for index in 0..1000usize {
            text.extend_from_slice(format!("perf line {index:06} padding padding\r\n").as_bytes());
        }
        views[0].feed(&text);
        views[1].feed(&text);
        host.borrow_mut().begin_frame();
        views[0].tick_at(1000.0);
        views[1].tick_at(1000.0);
        host.borrow_mut().end_frame();
        let started = Instant::now();
        host.borrow_mut().begin_frame();
        views[0].tick_at(1000.0);
        views[1].tick_at(1000.0);
        host.borrow_mut().end_frame();
        let frame_ms = started.elapsed().as_secs_f64() * 1000.0;
        println!("[perf] composite 2 panes @ 1000 lines each: {frame_ms:.2} ms wall");
        numbers.insert("frame_2pane_1000ms".into(), serde_json::json!((frame_ms * 100.0).round() / 100.0));
        assert!(frame_ms < 5_000.0, "2-pane frame must stay bounded");
        assert_eq!(host.borrow().contexts_built, 1, "still one context");
    }

    // ── HostLink command round-trip latency (real kernel) ─────────────
    let root = std::env::temp_dir().join(format!("ridge-perf-{}", uuid::Uuid::new_v4()));
    let kernel = boot_inprocess(root.clone()).expect("kernel boot");
    let link = HostLink::connect(kernel.endpoint.clone()).expect("link");
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut sent_at: Option<Instant> = None;
    let mut rtt_ms = 0.0f64;
    loop {
        for event in link.drain_events(64) {
            match event {
                HostEvent::Connected { .. } if sent_at.is_none() => {
                    let workspace = WorkspaceId::new();
                    let pane = PaneId::new();
                    sent_at = Some(Instant::now());
                    link.send(HostCommand::SpawnTerminal {
                        id: CommandId(1),
                        workspace,
                        pane,
                        entry: "dashboard".into(),
                        cwd: root.display().to_string(),
                    })
                    .expect("spawn");
                }
                HostEvent::PaneReady { .. } => {
                    rtt_ms = sent_at
                        .map(|at| at.elapsed().as_secs_f64() * 1000.0)
                        .unwrap_or_default();
                    println!("[perf] HostLink spawn round-trip: {rtt_ms:.1} ms");
                    numbers.insert("hostlink_spawn_rtt_ms".into(), serde_json::json!((rtt_ms * 10.0).round() / 10.0));
                    assert!(rtt_ms < 15_000.0, "spawn round-trip must stay bounded");
                    break;
                }
                _ => {}
            }
        }
        if numbers.contains_key("hostlink_spawn_rtt_ms") {
            break;
        }
        assert!(Instant::now() < deadline, "rtt deadline");
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = ridge_client::kernel_client::destroy_domain_pty(
        &kernel.endpoint,
        PaneId::new().0,
    );

    // ── archive the numbers ───────────────────────────────────────────
    let dir = std::path::Path::new("artifacts");
    let _ = std::fs::create_dir_all(dir);
    let payload = serde_json::Value::Object(numbers);
    std::fs::write(
        dir.join("perf-baseline.json"),
        serde_json::to_string_pretty(&payload).expect("serialize"),
    )
    .expect("write perf baseline");
    println!("[perf] archived to artifacts/perf-baseline.json");
    let _ = (host, views);
}
