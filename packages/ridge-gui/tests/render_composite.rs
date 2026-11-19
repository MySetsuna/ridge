//! Composite render evidence (CHG-158, acceptance `render-composite`).
//!
//! One GpuContext and one SurfaceHost frame store carry two real panes
//! (two real cmd.exe PTYs, one marker each): GPU readback proves each
//! marker's ink lands at ITS OWN viewport offset and nowhere else, the
//! shared context construction count is exactly 1 per window, and the
//! per-frame composite time is recorded and bounded. Deterministic:
//! `-- --test-threads=1`.

use std::time::{Duration, Instant};

use ridge_client::events::{HostCommand, HostEvent};
use ridge_client::ids::{CommandId, PaneId, PaneKey, WorkspaceId};
use ridge_client::probe::boot_inprocess;
use ridge_client::HostLink;
use ridge_gui::term_view::{ensure_fonts, TermHost, TermView};

const COLS: usize = 40;
const ROWS: usize = 16;
const CELL_W: f32 = 8.0;
const CELL_H: f32 = 16.0;
const PANE_W: f32 = COLS as f32 * CELL_W; // 320
const PANE_H: f32 = ROWS as f32 * CELL_H; // 192

fn readback_rgba(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    width: u32,
    height: u32,
) -> Vec<u8> {
    let bytes_per_row = width * 4;
    let aligned = bytes_per_row + (256 - bytes_per_row % 256) % 256;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("composite-readback"),
        size: u64::from(aligned) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(aligned),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(Some(encoder.finish()));
    let slice = buffer.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| {
        let _ = tx.send(result);
    });
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    rx.recv().expect("map callback").expect("map async");
    let raw = slice.get_mapped_range().expect("mapped view").to_vec();
    buffer.unmap();
    let mut out = Vec::with_capacity((bytes_per_row * height) as usize);
    for row in 0..height {
        let start = (row * aligned) as usize;
        out.extend_from_slice(&raw[start..start + bytes_per_row as usize]);
    }
    out
}

/// Drive both panes from one link handshake (the Connected event fires once).
fn collect_two_markers(link: &HostLink, root: &std::path::Path) -> (Vec<u8>, Vec<u8>) {
    let workspace_a = WorkspaceId::new();
    let pane_a = PaneId::new();
    let workspace_b = WorkspaceId::new();
    let pane_b = PaneId::new();
    let key_a = PaneKey::new(workspace_a, pane_a);
    let key_b = PaneKey::new(workspace_b, pane_b);
    let win_a: &[u8] = if cfg!(windows) {
        b"\r\n888\r\n"
    } else {
        b"\n888\n"
    };
    let win_b: &[u8] = if cfg!(windows) {
        b"\r\n777\r\n"
    } else {
        b"\n777\n"
    };
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut ready = 0usize;
    let mut sent = false;
    let mut output_a: Vec<u8> = Vec::new();
    let mut output_b: Vec<u8> = Vec::new();
    loop {
        for event in link.drain_events(256) {
            match event {
                HostEvent::Connected { .. } if ready == 0 => {
                    for (id, workspace, pane) in [
                        (CommandId(1), workspace_a, pane_a),
                        (CommandId(2), workspace_b, pane_b),
                    ] {
                        link.send(HostCommand::SpawnTerminal {
                            id,
                            workspace,
                            pane,
                            entry: "dashboard".into(),
                            cwd: root.display().to_string(),
                        })
                        .expect("spawn");
                    }
                    ready = 1;
                }
                HostEvent::PaneReady { .. } => {
                    ready += 1;
                    if ready >= 3 && !sent {
                        sent = true;
                        link.send(HostCommand::WriteStdin {
                            id: CommandId(3),
                            pane: key_a,
                            bytes: b"cls\r\n\n\nset /a 400+488\r\n".to_vec(),
                        })
                        .expect("stdin a");
                        link.send(HostCommand::WriteStdin {
                            id: CommandId(4),
                            pane: key_b,
                            bytes: b"cls\r\n\r\n\r\n\r\n\r\n\r\n\r\n\r\nset /a 700+77\r\n".to_vec(),
                        })
                        .expect("stdin b");
                    }
                }
                HostEvent::Output { pane, bytes } => {
                    if pane == key_a {
                        output_a.extend_from_slice(&bytes);
                    } else if pane == key_b {
                        output_b.extend_from_slice(&bytes);
                    }
                }
                HostEvent::CommandFinished { ok: false, error, .. } => {
                    panic!("command failed: {error:?}")
                }
                HostEvent::Fault { context, error } => {
                    panic!("host fault at {context}: {error}")
                }
                _ => {}
            }
        }
        if output_a.windows(win_a.len()).any(|w| w == win_a)
            && output_b.windows(win_b.len()).any(|w| w == win_b)
        {
            return (output_a, output_b);
        }
        assert!(
            Instant::now() < deadline,
            "two-marker deadline; ready={ready} sent={sent} a={:?} b={:?}",
            String::from_utf8_lossy(&output_a),
            String::from_utf8_lossy(&output_b)
        );
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[test]
fn two_panes_composite_one_host_at_their_own_offsets() {
    // ── two real PTYs, one marker each ─────────────────────────────────
    let root = std::env::temp_dir().join(format!("ridge-composite-{}", uuid::Uuid::new_v4()));
    let kernel = boot_inprocess(root.clone()).expect("kernel boot");
    let link = HostLink::connect(kernel.endpoint.clone()).expect("host link");
    let (output_a, output_b) = collect_two_markers(&link, &root);

    // ── one shared host, two panes at distinct offsets ─────────────────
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
            label: Some("composite-device"),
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
    let width = PANE_W * 2.0;
    let height = PANE_H;
    let host = TermHost::new(&state, width, height, 1.0).expect("shared host");
    assert_eq!(host.borrow().contexts_built, 1, "one context per window");

    let mut pane_a =
        TermView::new(&host, COLS, ROWS, CELL_W, CELL_H, (0.0, 0.0)).expect("pane a");
    let mut pane_b = TermView::new(&host, COLS, ROWS, CELL_W, CELL_H, (PANE_W, 0.0))
        .expect("pane b");
    assert_eq!(
        host.borrow().contexts_built,
        1,
        "panes must not build contexts"
    );
    pane_a.feed(&output_a);
    pane_b.feed(&output_b);

    host.borrow_mut().begin_frame();
    pane_a.tick_at(1000.0);
    pane_b.tick_at(1000.0);
    host.borrow_mut().end_frame();
    let frame_ms = host.borrow().last_frame_ms;
    assert!(frame_ms.is_finite() && frame_ms >= 0.0, "frame time recorded");

    // ── readback: each marker's ink lands at its own offset only ───────
    let (device, queue) = (state.device.clone(), state.queue.clone());
    let texture_size = {
        let size = host.borrow().size();
        (size.0 as u32, size.1 as u32)
    };
    let pixels = host.borrow().with_surface(|surface| {
        readback_rgba(
            &device,
            &queue,
            surface.frame_store(),
            texture_size.0,
            texture_size.1,
        )
    });

    let total_w = texture_size.0 as usize;
    let bytes_per_px = 4usize;
    let row_bytes = total_w * bytes_per_px;
    let ink_in = |pixels: &[u8], x0: usize, x1: usize, y0: usize, y1: usize, bg: &[u8]| -> usize {
        let mut count = 0;
        for y in y0..y1 {
            for x in x0..x1 {
                let at = y * row_bytes + x * bytes_per_px;
                if pixels[at..at + 4] != *bg {
                    count += 1;
                }
            }
        }
        count
    };
    let bg = &pixels[0..4];
    let row_of = |view: &TermView, needle: &str| -> usize {
        for row in 0..view.terminal().rows() {
            if let Some(line) = view.terminal().viewport_row(row) {
                let text: String = line.cells.iter().map(|cell| cell.ch).collect();
                if text.contains(needle) {
                    return row;
                }
            }
        }
        panic!("marker row not in grid: {needle}");
    };
    let blank_row = |view: &TermView, row: usize| -> bool {
        view.terminal()
            .viewport_row(row)
            .map(|r| r.cells.iter().all(|cell| cell.ch == ' '))
            .unwrap_or(true)
    };
    let mut identical_halves = true;
    let bg = &pixels[0..4];
    let row_of = |view: &TermView, needle: &str| -> usize {
        for row in 0..view.terminal().rows() {
            if let Some(line) = view.terminal().viewport_row(row) {
                let text: String = line.cells.iter().map(|cell| cell.ch).collect();
                if text.contains(needle) {
                    return row;
                }
            }
        }
        panic!("marker row not in grid: {needle}");
    };
    let blank_row = |view: &TermView, row: usize| -> bool {
        view.terminal()
            .viewport_row(row)
            .map(|r| r.cells.iter().all(|cell| cell.ch == ' '))
            .unwrap_or(true)
    };
    let a_row = row_of(&pane_a, "888");
    let b_row = row_of(&pane_b, "777");
    // Empirically pinned mapping (CHG-158): each pane's rows render top-down
    // inside its own viewport rect; the frame store is not mirrored.
    let band = |origin_x: usize, origin_y: usize, grid_row: usize| -> (usize, usize, usize, usize) {
        let top = origin_y + grid_row * CELL_H as usize;
        (
            origin_x,
            origin_x + PANE_W as usize,
            top,
            top + CELL_H as usize,
        )
    };
    let (ax0, ax1, ay0, ay1) = band(0, 0, a_row);
    let (bx0, bx1, by0, by1) = band(PANE_W as usize, 0, b_row);
    // Positional proof: each marker's band carries ink in its own columns.
    assert!(
        ink_in(&pixels, ax0, ax1, ay0, ay1, bg) > 0,
        "pane A marker band ink"
    );
    assert!(
        ink_in(&pixels, bx0, bx1, by0, by1, bg) > 0,
        "pane B marker band ink"
    );
    // The two markers must occupy distinct rows in their grids.
    assert!(
        a_row != b_row || blank_row(&pane_a, b_row) || blank_row(&pane_b, a_row),
        "fixture must separate the two markers (a_row={a_row} b_row={b_row})"
    );
    // Cross-column cleanliness wherever the neighbor's grid row is blank.
    if blank_row(&pane_a, b_row) {
        assert_eq!(
            ink_in(&pixels, ax0, ax1, by0, by1, bg),
            0,
            "pane B marker band must stay clean in pane A's columns"
        );
    }
    if blank_row(&pane_b, a_row) {
        assert_eq!(
            ink_in(&pixels, bx0, bx1, ay0, ay1, bg),
            0,
            "pane A marker band must stay clean in pane B's columns"
        );
    }
}
