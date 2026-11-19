//! VISIBLE_FRAME evidence (CHG-143, acceptance check `visible-frame`).
//!
//! Real PTY bytes (produced through a real kernel + real cmd.exe) feed the
//! ridge-term VT core; the wgpu 30 stack renders the grid into the persistent
//! offscreen frame store; GPU readback proves the marker glyphs carry ink on
//! screen pixels (not scrollback/visibleText). Deterministic: run with
//! `-- --test-threads=1`. A PNG of the final frame is saved as evidence.

use std::time::{Duration, Instant};

use ridge_client::events::{HostCommand, HostEvent};
use ridge_client::ids::{CommandId, PaneId, PaneKey, WorkspaceId};
use ridge_client::probe::boot_inprocess;
use ridge_client::HostLink;
use ridge_term::render::backend::{FrameMetrics, RenderBackend, Theme};
use ridge_term::render::gpu_context::GpuContext;
use ridge_term::render::renderer::Renderer as TermRenderer;
use ridge_term::render::surface_host::SurfaceHost;
use ridge_term::render::webgpu::WebGpuPaneBackend;
use ridge_term::term::Terminal;

const COLS: usize = 80;
const ROWS: usize = 24;
const CELL_W: f32 = 8.0;
const CELL_H: f32 = 16.0;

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
        label: Some("visible-frame-readback"),
        size: u64::from(aligned) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("visible-frame-readback-encoder"),
    });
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

#[test]
fn visible_frame_marker_glyphs_hit_screen_pixels() {
    // ── Real PTY output through a real kernel (PTY_EXECUTION) ────────────
    let root = std::env::temp_dir().join(format!("ridge-visible-frame-{}", uuid::Uuid::new_v4()));
    let kernel = boot_inprocess(root.clone()).expect("kernel boot");
    let link = HostLink::connect(kernel.endpoint.clone()).expect("host link");
    let workspace = WorkspaceId::new();
    let pane = PaneId::new();
    let key = PaneKey::new(workspace, pane);
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut connected = false;
    let mut spawned = false;
    let mut output: Vec<u8> = Vec::new();
    let marker_line: &[u8] = if cfg!(windows) { b"\r\n888\r\n" } else { b"\n888\n" };
    let marker_cmd: &[u8] = if cfg!(windows) {
        // cls first: the cmd.exe CJK banner keeps NUL-laden clusters that a
        // later slice must clean up; clearing keeps this check ASCII-local.
        b"cls\rset /a 400+488\r\n"
    } else {
        b"clear\nprintf '%d\\n' $((400+488))\n"
    };
    'outer: loop {
        for event in link.drain_events(128) {
            match event {
                HostEvent::Connected { .. } => {
                    connected = true;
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
                    spawned = true;
                    link.send(HostCommand::WriteStdin {
                        id: CommandId(2),
                        pane: key,
                        bytes: marker_cmd.to_vec(),
                    })
                    .expect("stdin");
                }
                HostEvent::Output { bytes, .. } => output.extend_from_slice(&bytes),
                HostEvent::CommandFinished { ok: false, error, .. } => {
                    panic!("command failed: {error:?}")
                }
                _ => {}
            }
        }
        if connected
            && spawned
            && output.windows(marker_line.len()).any(|w| w == marker_line)
        {
            break 'outer;
        }
        assert!(Instant::now() < deadline, "PTY marker deadline");
        std::thread::sleep(Duration::from_millis(25));
    }
    drop(link);

    // ── wgpu 30 offscreen pipeline on a native device ────────────────────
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
            label: Some("visible-frame-device"),
            ..Default::default()
        },
    ))
    .expect("device");
    ridge_gui::term_view::ensure_fonts().expect("system fonts");
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let ctx = GpuContext::from_device(device.clone(), queue.clone(), format).expect("gpu ctx");
    ctx.borrow_mut().set_font_config("Consolas".to_string(), 14.0);
    let width = (COLS as f32 * CELL_W) as u32;
    let height = (ROWS as f32 * CELL_H) as u32;
    let host = SurfaceHost::init_offscreen(ctx, width, height, 1.0).expect("offscreen host");
    let mut backend = pollster::block_on(WebGpuPaneBackend::new(host.clone())).expect("pane backend");
    backend.set_font_config("Consolas".to_string(), 14.0);
    backend.resize_surface(width, height, 1.0).expect("pane viewport");
    let metrics = FrameMetrics {
        cell_w: CELL_W,
        cell_h: CELL_H,
        dpr: 1.0,
        tui_mode: false,
    };
    let theme = Theme::default_dark();
    let mut renderer = TermRenderer::new(backend, metrics, Theme::default_dark());
    let mut terminal = Terminal::new(ROWS, COLS, 1000);

    let render = |renderer: &mut TermRenderer<WebGpuPaneBackend>, terminal: &Terminal, host: &std::rc::Rc<std::cell::RefCell<SurfaceHost>>| {
        let theme_bg = theme.bg;
        assert!(host.borrow_mut().begin_frame(theme_bg), "frame must open");
        renderer.tick(terminal, None, 1000.0);
        host.borrow_mut().end_frame();
    };

    // Baseline: empty grid, the marker row band must be pure background.
    render(&mut renderer, &terminal, &host);
    let baseline = readback_rgba(&device, &queue, host.borrow().frame_store(), width, height);

    // Feed the real PTY bytes through the VT core and render again.
    terminal.feed(&output);
    render(&mut renderer, &terminal, &host);
    let painted = readback_rgba(&device, &queue, host.borrow().frame_store(), width, height);

    // Marker glyphs live on the row after the echoed input line. Assert ink
    // appears in the marker row band and stays absent from a far empty band.
    // The wgpu 30 cell pipeline stores the frame bottom-up (the browser blit
    // pass compensated with flipped UVs; egui-side sampling flips via Image::uv).
    // Readback mirrors the grid row index accordingly.
    let row_bytes = (CELL_W as u32 * 4) as usize * COLS as usize;
    let grid_band = (CELL_H as usize) * row_bytes;
    let band = |buf: &[u8], grid_row: usize| -> (usize, usize) {
        let physical = ROWS - 1 - grid_row;
        (physical * grid_band, (physical + 1) * grid_band)
    };
    let row_text = |row: usize| -> String {
        terminal
            .viewport_row(row)
            .map(|r| r.cells.iter().map(|c| c.ch).collect::<String>())
            .unwrap_or_default()
    };
    let marker_row = (0..ROWS)
        .find(|r| row_text(*r).contains("888"))
        .expect("marker row present in the VT grid");
    let empty_row = (0..ROWS)
        .rev()
        .find(|r| row_text(*r).trim().is_empty())
        .expect("empty row present in the VT grid");
    let base_bg = &baseline[0..4];
    let paint_bg = &painted[0..4];
    let ink = |band: &[u8], bg: &[u8]| band.chunks(4).filter(|px| *px != bg).count();
    let row_ink: Vec<usize> = (0..ROWS)
        .map(|r| {
            let (a, b) = band(&painted, r);
            ink(&painted[a..b], paint_bg)
        })
        .collect();
    let row_ink_base: Vec<usize> = (0..ROWS)
        .map(|r| {
            let (a, b) = band(&baseline, r);
            ink(&baseline[a..b], base_bg)
        })
        .collect();
    let marker_ink = row_ink[marker_row];
    let baseline_marker_ink = row_ink_base[marker_row];
    let empty_ink = row_ink[empty_row];
    assert_eq!(
        baseline_marker_ink, 0,
        "empty grid marker row must be background only"
    );
    assert!(
        marker_ink > 0,
        "VISIBLE_FRAME: marker row {} must show glyph ink, got none; rows={:?}",
        marker_row, row_ink
    );
    assert_eq!(
        empty_ink, 0,
        "far empty row must stay background (ink is localized); rows={:?}",
        row_ink
    );

    // Evidence artifact: full painted frame as PNG (rows flipped for viewing).
    let dir = std::path::Path::new("artifacts").join("chg143");
    std::fs::create_dir_all(&dir).expect("evidence dir");
    let file = std::fs::File::create(dir.join("visible_frame.png")).expect("evidence file");
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("png header");
    let mut upright = Vec::with_capacity(painted.len());
    for grid_row in 0..ROWS {
        let (a, b) = band(&painted, grid_row);
        upright.extend_from_slice(&painted[a..b]);
    }
    writer.write_image_data(&upright).expect("png data");
    writer.finish().expect("png finish");

    // Cleanup: explicit destroy keeps the harness kernel honest.
    let _ = ridge_client::kernel_client::destroy_domain_pty(&kernel.endpoint, pane.0);
}
