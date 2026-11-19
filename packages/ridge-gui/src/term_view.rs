//! One terminal pane for the egui desktop (CHG-143 vertical slice).
//!
//! Real VT core (ridge-term parser/grid) fed with real PTY bytes, rendered by
//! the wgpu 30 ridge-term stack (cell.wgsl glyph instances + atlas) into the
//! persistent offscreen frame store, shown by egui through a native texture.
//! Single presentation host: egui-wgpu's Device/Queue/target format; no
//! second configure/acquire/present. 0-sized layouts skip drawing entirely.

use std::cell::RefCell;
use std::rc::Rc;

use eframe::egui;
use ridge_term::render::backend::{FrameMetrics, RenderBackend, Theme};
use ridge_term::render::gpu_context::GpuContext;
use ridge_term::render::renderer::Renderer as TermRenderer;
use ridge_term::render::surface_host::SurfaceHost;
use ridge_term::render::webgpu::WebGpuPaneBackend;
use ridge_term::presentation::RenderTerminal;
use ridge_term::term::Terminal;

use crate::input::{InputOutcome, InputTranslator};
use crate::selection::{selected_text, SelectionState};

/// Register system SFNT fonts with the shared rasterizer (native path; the
/// browser build receives fonts from the host instead). Idempotent.
pub fn ensure_fonts() -> Result<(), String> {
    let dir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".to_string());
    let mut registered = false;
    for name in ["consola.ttf", "cour.ttf", "arial.ttf", "seguisym.ttf"] {
        let path = format!(r"{dir}\Fonts\{name}");
        if let Ok(bytes) = std::fs::read(&path) {
            registered |= ridge_term_font::register_font_data(bytes).unwrap_or(false);
        }
    }
    if registered {
        Ok(())
    } else {
        Err("FONT_DATA_MISSING: no system font could be registered".into())
    }
}

pub struct TermView {
    terminal: Terminal,
    host: Rc<RefCell<SurfaceHost>>,
    renderer: TermRenderer<WebGpuPaneBackend>,
    metrics: FrameMetrics,
    theme: Theme,
    texture_id: Option<egui::TextureId>,
    css_size: (f32, f32),
    dpr: f32,
    dirty: bool,
    input: InputTranslator,
    selection: SelectionState,
    active_range: Option<ridge_term::selection::Range>,
}

impl TermView {
    /// Build the view on egui-wgpu's device/queue/target format. `cell_w` /
    /// `cell_h` are CSS pixels; the host derives device pixels via `dpr`.
    pub fn new(
        state: &egui_wgpu::RenderState,
        cols: usize,
        rows: usize,
        cell_w: f32,
        cell_h: f32,
        dpr: f32,
    ) -> Result<Self, String> {
        ensure_fonts()?;
        let ctx = GpuContext::from_device(
            state.device.clone(),
            state.queue.clone(),
            state.target_format,
        )?;
        ctx.borrow_mut()
            .set_font_config("Consolas".to_string(), 14.0);
        let css_size = (cols as f32 * cell_w, rows as f32 * cell_h);
        let host = SurfaceHost::init_offscreen(
            ctx,
            css_size.0.max(1.0) as u32,
            css_size.1.max(1.0) as u32,
            dpr,
        )?;
        let mut backend = pollster::block_on(WebGpuPaneBackend::new(host.clone()))?;
        backend.set_font_config("Consolas".to_string(), 14.0);
        backend
            .resize_surface(css_size.0.max(1.0) as u32, css_size.1.max(1.0) as u32, dpr)
            .map_err(|error| format!("pane viewport: {error}"))?;
        let metrics = FrameMetrics {
            cell_w,
            cell_h,
            dpr,
            tui_mode: false,
        };
        let renderer = TermRenderer::new(backend, metrics, Theme::default_dark());
        let terminal = Terminal::new(rows, cols, 1000);
        Ok(Self {
            terminal,
            host,
            renderer,
            metrics,
            theme: Theme::default_dark(),
            texture_id: None,
            css_size,
            dpr,
            dirty: true,
            input: InputTranslator::new(),
            selection: SelectionState::new(),
            active_range: None,
        })
    }

    /// Feed raw PTY output bytes into the VT core.
    pub fn feed(&mut self, bytes: &[u8]) {
        self.terminal.feed(bytes);
        self.dirty = true;
    }

    /// Live resize: VT grid + frame store + pane viewport move together.
    /// A 0-row/0-col grid is never requested (grid floors at 1x1; the host
    /// skips drawing for empty extents).
    pub fn resize(&mut self, cols: usize, rows: usize) {
        let rows = rows.max(1);
        let cols = cols.max(1);
        self.terminal.resize(rows, cols);
        self.css_size = (cols as f32 * self.metrics.cell_w, rows as f32 * self.metrics.cell_h);
        let backing_w = (self.css_size.0 * self.dpr).round().max(1.0) as u32;
        let backing_h = (self.css_size.1 * self.dpr).round().max(1.0) as u32;
        if let Err(error) = self
            .host
            .borrow_mut()
            .resize(self.css_size.0.max(1.0) as u32, self.css_size.1.max(1.0) as u32, self.dpr)
        {
            eprintln!("term view resize failed: {error}");
        }
        let _ = (backing_w, backing_h);
        if let Err(error) = self
            .renderer
            .backend_mut()
            .resize_surface(self.css_size.0.max(1.0) as u32, self.css_size.1.max(1.0) as u32, self.dpr)
        {
            eprintln!("term pane resize failed: {error}");
        }
        self.renderer.invalidate_all();
        self.drop_texture();
        self.dirty = true;
    }

    fn drop_texture(&mut self) {
        // The frame store texture is recreated on resize; the egui-side id
        // must be freed and re-registered against the new view.
        self.texture_id = None;
    }

    /// Render one frame into the persistent offscreen frame store.
    pub fn render_frame(&mut self, state: &egui_wgpu::RenderState) {
        let theme_bg = self.theme.bg;
        let opened = self.host.borrow_mut().begin_frame(theme_bg);
        if opened {
            self.renderer
            .tick(&self.terminal, self.active_range, now_ms());
            self.host.borrow_mut().end_frame();
        }
        if self.texture_id.is_none() {
            let view = self.host.borrow();
            let id = state.renderer.write().register_native_texture(
                &state.device,
                view.frame_store_view(),
                wgpu::FilterMode::Nearest,
            );
            drop(view);
            self.texture_id = Some(id);
        }
        self.dirty = false;
    }

    /// Drain egui input events into PTY bytes for THIS pane (sole owner).
    /// Keyboard/IME bytes and kernel-generated replies share one ordered
    /// stream; a pane switch resets the translator first.
    pub fn process_events(&mut self, events: &[egui::Event]) -> Vec<u8> {
        let modes = *self.terminal.modes();
        let mut out = Vec::new();
        for event in events {
            match self.input.on_event(event, &modes) {
                InputOutcome::Ignored => {}
                InputOutcome::Bytes(bytes) => {
                    out.extend_from_slice(&bytes);
                    self.terminal.scroll_to_bottom();
                    self.selection.clear();
                    self.active_range = None;
                }
                InputOutcome::Preedit => {
                    let cursor = self.terminal.cursor_position();
                    if self.input.preedit().is_empty() {
                        self.renderer.clear_preedit();
                    } else {
                        self.renderer.set_preedit(
                            self.input.preedit().to_string(),
                            cursor.row,
                            cursor.col,
                        );
                    }
                    self.dirty = true;
                }
            }
        }
        out.extend_from_slice(&self.terminal.take_pending_response());
        if !out.is_empty() {
            self.dirty = true;
        }
        out
    }

    /// Mouse wheel pages the scrollback viewport (live rows untouched).
    pub fn scroll_wheel(&mut self, delta_lines: f32) {
        if delta_lines < 0.0 {
            self.terminal.scroll_up_view((-delta_lines) as usize);
        } else if delta_lines > 0.0 {
            self.terminal.scroll_down_view(delta_lines as usize);
        }
        self.dirty = true;
    }

    /// Begin a mouse selection drag at pane-local CSS coordinates.
    pub fn selection_begin(&mut self, x: f32, y: f32) {
        let pos = SelectionState::cell_at(
            x,
            y,
            self.metrics.cell_w,
            self.metrics.cell_h,
            self.terminal.rows(),
            self.terminal.cols(),
        );
        self.selection.begin(pos);
    }

    pub fn selection_drag(&mut self, x: f32, y: f32) {
        let pos = SelectionState::cell_at(
            x,
            y,
            self.metrics.cell_w,
            self.metrics.cell_h,
            self.terminal.rows(),
            self.terminal.cols(),
        );
        self.selection.drag(pos);
        self.active_range = self.selection.range();
        self.dirty = true;
    }

    /// Finish the drag; returns the copied text (caller puts it on the
    /// clipboard). A degenerate drag clears the selection silently.
    pub fn selection_finish(&mut self) -> Option<String> {
        let range = self.selection.finish();
        self.active_range = range;
        self.dirty = true;
        range.map(|range| selected_text(&self.terminal, range))
    }

    /// Input ownership moves with the user: IME anchor + preedit must not
    /// follow into the next pane.
    pub fn reset_input(&mut self) {
        self.input.reset();
        self.renderer.clear_preedit();
        self.selection.clear();
        self.active_range = None;
        self.dirty = true;
    }

    /// Draw into the egui frame; renders the GPU frame first when dirty.
    /// Returns the interactive response (drag selects text).
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        state: &egui_wgpu::RenderState,
    ) -> egui::Response {
        if self.dirty {
            self.render_frame(state);
        }
        if let Some(id) = self.texture_id {
            // The frame store is bottom-up (legacy blit compensated in the
            // browser); flip the UV rect so egui samples it upright.
            ui.add(
                egui::Image::new((id, egui::vec2(self.css_size.0, self.css_size.1)))
                    .uv(egui::Rect::from_min_max(
                        egui::pos2(0.0, 1.0),
                        egui::pos2(1.0, 0.0),
                    ))
                    .sense(egui::Sense::click_and_drag()),
            )
        } else {
            ui.allocate_response(
                egui::vec2(self.css_size.0, self.css_size.1),
                egui::Sense::click_and_drag(),
            )
        }
    }

    pub fn terminal(&self) -> &Terminal {
        &self.terminal
    }

    pub fn css_size(&self) -> (f32, f32) {
        self.css_size
    }
}

fn now_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64() * 1000.0)
        .unwrap_or(0.0)
}
