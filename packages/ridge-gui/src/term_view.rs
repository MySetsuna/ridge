//! Terminal presentation for the egui desktop (CHG-143 + CHG-158).
//!
//! Shared-host model (goal §三): ONE GpuContext and ONE SurfaceHost frame
//! store per window; every pane composites through its own WebGpuPaneBackend
//! at a viewport offset into that single frame store. egui shows one texture
//! and each view crops its region. One begin/end per frame; panes only tick.
//! Single presentation host on egui-wgpu's Device/Queue/target format — no
//! second configure/acquire/present. 0-sized layouts skip drawing entirely.

use std::cell::RefCell;
use std::rc::Rc;

use eframe::egui;
use ridge_term::presentation::RenderTerminal;
use ridge_term::render::backend::{FrameMetrics, RenderBackend, Theme};
use ridge_term::render::gpu_context::GpuContext;
use ridge_term::render::renderer::Renderer as TermRenderer;
use ridge_term::render::surface_host::SurfaceHost;
use ridge_term::render::webgpu::WebGpuPaneBackend;
use ridge_term::term::Terminal;

use crate::input::{InputOutcome, InputTranslator};
use crate::selection::{selected_text, SelectionState};

/// Register system SFNT fonts with the shared rasterizer (native path; the
/// browser build receives fonts from the host instead). Idempotent.
pub fn ensure_fonts() -> Result<(), String> {
    let dir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".to_string());
    let mut registered = false;
    // Latin first (monospace primaries), then CJK faces (CHG-171: without
    // these every Chinese glyph falls to the notdef box).
    for name in [
        "consola.ttf",
        "cour.ttf",
        "arial.ttf",
        "seguisym.ttf",
        "msyh.ttc",
        "simsun.ttc",
    ] {
        let path = format!(r"{dir}\Fonts\{name}");
        if let Ok(bytes) = std::fs::read(&path) {
            // Ok(true) = registered now; Ok(false) = already present — both
            // satisfy the rasterizer. Only a hard error disqualifies a file.
            if ridge_term_font::register_font_data(bytes).is_ok() {
                registered = true;
            }
        }
    }
    if registered {
        Ok(())
    } else {
        Err("FONT_DATA_MISSING: no system font could be registered".into())
    }
}

/// The window's single presentation host (CHG-158 composite).
pub struct TermHost {
    ctx: Rc<RefCell<GpuContext>>,
    surface: Rc<RefCell<SurfaceHost>>,
    texture_id: Option<egui::TextureId>,
    size: (f32, f32),
    dpr: f32,
    /// GPU context construction count — must stay 1 per window (R2 guard).
    pub contexts_built: usize,
    /// Wall time of the last begin→end frame, milliseconds.
    pub last_frame_ms: f64,
    frame_started: Option<std::time::Instant>,
    pub theme: Theme,
    /// Shared font configuration (family, CSS px); panes inherit it.
    font: (String, f32),
}

impl TermHost {
    pub fn new(
        state: &egui_wgpu::RenderState,
        width_css: f32,
        height_css: f32,
        dpr: f32,
    ) -> Result<Rc<RefCell<Self>>, String> {
        ensure_fonts()?;
        let ctx = GpuContext::from_device(
            state.device.clone(),
            state.queue.clone(),
            state.target_format,
        )?;
        let font = ("Consolas".to_string(), 14.0);
        ctx.borrow_mut().set_font_config(font.0.clone(), font.1);
        let surface = SurfaceHost::init_offscreen(
            ctx.clone(),
            width_css.max(1.0) as u32,
            height_css.max(1.0) as u32,
            dpr,
        )?;
        Ok(Rc::new(RefCell::new(Self {
            ctx,
            surface,
            texture_id: None,
            size: (width_css, height_css),
            dpr,
            contexts_built: 1,
            last_frame_ms: 0.0,
            frame_started: None,
            theme: Theme::default_dark(),
            font,
        })))
    }

    /// Update the shared font configuration (settings font size / family).
    /// Invalidates the shared atlas; every pane re-rasterizes on miss.
    pub fn set_font(&mut self, family: String, size_px: f32) {
        if self.font.0 == family && (self.font.1 - size_px).abs() < 0.01 {
            return;
        }
        self.font = (family.clone(), size_px);
        self.ctx.borrow_mut().set_font_config(family, size_px);
    }

    /// The shared font configuration panes are created with.
    pub fn font(&self) -> (String, f32) {
        self.font.clone()
    }

    /// Frame lifecycle part 1: open the shared frame. Call once per frame.
    pub fn begin_frame(&mut self) {
        self.frame_started = Some(std::time::Instant::now());
        let theme_bg = self.theme.bg;
        let opened = self.surface.borrow_mut().begin_frame(theme_bg);
        if !opened {
            self.frame_started = None;
        }
    }

    /// Frame lifecycle part 3: composite + submit. Call once per frame after
    /// every pane has ticked.
    pub fn end_frame(&mut self) {
        if let Some(started) = self.frame_started.take() {
            self.surface.borrow_mut().end_frame();
            self.last_frame_ms = started.elapsed().as_secs_f64() * 1000.0;
        }
    }

    /// Register/refresh the single egui texture against the frame store.
    pub fn texture(&mut self, state: &egui_wgpu::RenderState) -> egui::TextureId {
        if self.texture_id.is_none() {
            let view = self.surface.borrow();
            let id = state.renderer.write().register_native_texture(
                &state.device,
                view.frame_store_view(),
                wgpu::FilterMode::Nearest,
            );
            self.texture_id = Some(id);
        }
        self.texture_id.expect("texture registered")
    }

    pub fn resize(&mut self, width_css: f32, height_css: f32) {
        self.size = (width_css.max(1.0), height_css.max(1.0));
        if let Err(error) = self.surface.borrow_mut().resize(
            self.size.0 as u32,
            self.size.1 as u32,
            self.dpr,
        ) {
            eprintln!("term host resize failed: {error}");
        }
        self.texture_id = None;
    }

    pub fn size(&self) -> (f32, f32) {
        self.size
    }

    /// Test/readback seam: run `f` against the shared surface host.
    pub fn with_surface<R>(&self, f: impl FnOnce(&SurfaceHost) -> R) -> R {
        f(&self.surface.borrow())
    }
}

/// One terminal pane: VT core + per-pane renderer with its own viewport
/// offset into the shared frame store.
pub struct TermView {
    terminal: Terminal,
    renderer: TermRenderer<WebGpuPaneBackend>,
    metrics: FrameMetrics,
    css_size: (f32, f32),
    origin: (f32, f32),
    dirty: bool,
    input: InputTranslator,
    selection: SelectionState,
    active_range: Option<ridge_term::selection::Range>,
    /// Kernel semantic events awaiting routing (CHG-186).
    events: Vec<ridge_term::term::terminal::KernelEvent>,
}

impl TermView {
    /// Open a pane at `origin` (CSS px in the shared frame store). The pane
    /// keeps its own uniforms/instance buffer; the atlas is shared. Font and
    /// theme follow the host; scrollback is the legacy 1000-line default.
    pub fn new(
        host: &Rc<RefCell<TermHost>>,
        cols: usize,
        rows: usize,
        cell_w: f32,
        cell_h: f32,
        origin: (f32, f32),
    ) -> Result<Self, String> {
        Self::with_scrollback(host, cols, rows, cell_w, cell_h, origin, 1000)
    }

    /// [`Self::new`] with an explicit scrollback budget (settings-driven).
    pub fn with_scrollback(
        host: &Rc<RefCell<TermHost>>,
        cols: usize,
        rows: usize,
        cell_w: f32,
        cell_h: f32,
        origin: (f32, f32),
        scrollback: usize,
    ) -> Result<Self, String> {
        let (dpr, surface, font, theme) = {
            let host = host.borrow();
            (host.dpr, host.surface.clone(), host.font(), host.theme.clone())
        };
        let css_size = (cols as f32 * cell_w, rows as f32 * cell_h);
        let mut backend = pollster::block_on(WebGpuPaneBackend::new(surface))?;
        backend.set_font_config(font.0, font.1);
        backend
            .resize_surface(
                css_size.0.max(1.0) as u32,
                css_size.1.max(1.0) as u32,
                dpr,
            )
            .map_err(|error| format!("pane viewport: {error}"))?;
        backend.set_viewport_offset(
            (origin.0 * dpr).round() as u32,
            (origin.1 * dpr).round() as u32,
        );
        let metrics = FrameMetrics {
            cell_w,
            cell_h,
            dpr,
            tui_mode: false,
        };
        let renderer = TermRenderer::new(backend, metrics, theme);
        let terminal = Terminal::new(rows, cols, scrollback);
        Ok(Self {
            terminal,
            renderer,
            metrics,
            css_size,
            origin,
            dirty: true,
            input: InputTranslator::new(),
            selection: SelectionState::new(),
            active_range: None,
            events: Vec::new(),
        })
    }

    /// Move the pane inside the shared frame (splitter drags).
    pub fn set_origin(&mut self, host: &Rc<RefCell<TermHost>>, x: f32, y: f32) {
        if (x - self.origin.0).abs() > 0.5 || (y - self.origin.1).abs() > 0.5 {
            self.origin = (x, y);
            let dpr = host.borrow().dpr;
            self.renderer
                .backend_mut()
                .set_viewport_offset((x * dpr).round() as u32, (y * dpr).round() as u32);
            self.renderer.invalidate_all();
            self.dirty = true;
        }
    }

    /// Feed raw PTY output bytes into the VT core.
    pub fn feed(&mut self, bytes: &[u8]) {
        self.terminal.feed(bytes);
        self.events.extend(self.terminal.take_pending_events());
        self.dirty = true;
    }

    /// Live resize of this pane's grid and viewport.
    pub fn resize(&mut self, cols: usize, rows: usize) {
        let rows = rows.max(1);
        let cols = cols.max(1);
        self.terminal.resize(rows, cols);
        self.css_size = (
            cols as f32 * self.metrics.cell_w,
            rows as f32 * self.metrics.cell_h,
        );
        let dpr = self.metrics.dpr;
        if let Err(error) = self.renderer.backend_mut().resize_surface(
            self.css_size.0.max(1.0) as u32,
            self.css_size.1.max(1.0) as u32,
            dpr,
        ) {
            eprintln!("term pane resize failed: {error}");
        }
        self.renderer.invalidate_all();
        self.dirty = true;
    }

    /// Update the cell metrics (settings font size change). The pane keeps
    /// its grid; the app's grid-follow logic re-grids against the new
    /// desired grid afterwards.
    pub fn set_cell_size(&mut self, cell_w: f32, cell_h: f32) {
        if (cell_w - self.metrics.cell_w).abs() < 0.01 && (cell_h - self.metrics.cell_h).abs() < 0.01
        {
            return;
        }
        self.metrics.cell_w = cell_w;
        self.metrics.cell_h = cell_h;
        self.css_size = (
            self.terminal.cols() as f32 * cell_w,
            self.terminal.rows() as f32 * cell_h,
        );
        let dpr = self.metrics.dpr;
        if let Err(error) = self.renderer.backend_mut().resize_surface(
            self.css_size.0.max(1.0) as u32,
            self.css_size.1.max(1.0) as u32,
            dpr,
        ) {
            eprintln!("term pane cell resize failed: {error}");
        }
        self.renderer.set_metrics(self.metrics);
        self.dirty = true;
    }

    /// Apply a new terminal palette (settings theme change).
    pub fn set_theme(&mut self, theme: Theme) {
        self.renderer.set_theme(theme);
        self.dirty = true;
    }

    /// Frame lifecycle part 2: encode this pane's rows (between the host's
    /// begin and end).
    pub fn tick(&mut self) {
        self.tick_at(now_ms());
    }

    /// Deterministic-clock variant (tests and replay): the renderer's TUI
    /// detection consults the clock, so a fixed clock keeps fills stable.
    pub fn tick_at(&mut self, now: f64) {
        self.renderer
            .tick_with_scroll(&self.terminal, self.active_range, now, &[]);
        self.dirty = false;
    }

    /// Drain egui input events into PTY bytes for THIS pane (sole owner).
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

    /// Draw this pane's crop of the shared frame store. The frame store is
    /// bottom-up; the UV rect flips and crops in one step. Returns the
    /// interactive response (drag selects text).
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        host: &Rc<RefCell<TermHost>>,
        state: &egui_wgpu::RenderState,
    ) -> egui::Response {
        let (texture_id, total) = {
            let mut host = host.borrow_mut();
            (host.texture(state), host.size())
        };
        let (x, y) = self.origin;
        let (w, h) = self.css_size;
        let u0 = (x / total.0).clamp(0.0, 1.0);
        let u1 = ((x + w) / total.0).clamp(0.0, 1.0);
        let v_top = 1.0 - ((y + h) / total.1).clamp(0.0, 1.0);
        let v_bottom = 1.0 - (y / total.1).clamp(0.0, 1.0);
        ui.add(
            egui::Image::new((texture_id, egui::vec2(w, h)))
                .uv(egui::Rect::from_min_max(
                    egui::pos2(u0, v_top),
                    egui::pos2(u1, v_bottom),
                ))
                .sense(egui::Sense::click_and_drag()),
        )
    }

    /// Does the app claim the pointer (PTY mouse reporting, CHG-183)?
    pub fn claims_mouse(&self) -> bool {
        crate::input::mouse_claimed(self.terminal.modes())
    }

    /// One gesture at pane-local CSS px → PTY bytes when claimed; `None`
    /// keeps local selection / history-scroll semantics.
    pub fn mouse_input(&mut self, gesture: &crate::input::MouseGesture) -> Option<Vec<u8>> {
        match crate::input::mouse_route(
            gesture,
            self.terminal.modes(),
            self.metrics.cell_w,
            self.metrics.cell_h,
            self.terminal.rows(),
            self.terminal.cols(),
        ) {
            crate::input::MouseOutcome::Bytes(bytes) => {
                self.dirty = true;
                Some(bytes)
            }
            crate::input::MouseOutcome::Local => None,
        }
    }

    /// Focus sequence for `?1004` (focus in/out).
    pub fn focus_seq(&self, focused: bool) -> Option<Vec<u8>> {
        crate::input::focus_bytes(self.terminal.modes(), focused)
    }

    /// Drain the core's semantic events (title / cwd / bell, CHG-186).
    pub fn drain_kernel_events(&mut self) -> Vec<ridge_term::term::terminal::KernelEvent> {
        std::mem::take(&mut self.events)
    }

    /// Double-click: word selection via the core's Unicode-aware model
    /// (CJK runs select as one word — the core owns segmentation).
    pub fn select_word_at_px(&mut self, x: f32, y: f32) {
        let pos = SelectionState::cell_at(
            x,
            y,
            self.metrics.cell_w,
            self.metrics.cell_h,
            self.terminal.rows(),
            self.terminal.cols(),
        );
        let mut selection = ridge_term::selection::Selection::new();
        selection.select_word(&self.terminal, pos.row, pos.col);
        self.active_range = selection.range_in_viewport(&self.terminal);
        self.dirty = true;
    }

    /// Triple-click: whole-line selection.
    pub fn select_line_at_px(&mut self, x: f32, y: f32) {
        let pos = SelectionState::cell_at(
            x,
            y,
            self.metrics.cell_w,
            self.metrics.cell_h,
            self.terminal.rows(),
            self.terminal.cols(),
        );
        let mut selection = ridge_term::selection::Selection::new();
        selection.select_line(&self.terminal, pos.row);
        self.active_range = selection.range_in_viewport(&self.terminal);
        self.dirty = true;
    }

    /// Select the whole screen (the context-menu Select All).
    pub fn select_all(&mut self) {
        let mut selection = ridge_term::selection::Selection::new();
        selection.select_all(&self.terminal);
        self.active_range = selection.range_in_viewport(&self.terminal);
        self.dirty = true;
    }

    /// The active selection as text (the copy seam).
    pub fn selection_text(&self) -> Option<String> {
        self.active_range
            .map(|range| selected_text(&self.terminal, range))
    }

    /// Clear the screen keeping the prompt (the old Clear menu item).
    pub fn clear_preserving_prompt(&mut self) {
        self.terminal.clear_terminal_preserving_prompt();
        self.renderer.invalidate_all();
        self.dirty = true;
    }

    /// TUI crash rescue: reset the local input modes (parser state only —
    /// nothing is written to the PTY).
    pub fn reset_input_modes(&mut self) {
        self.terminal.feed(crate::input::RESET_INPUT_MODES);
        self.input.reset();
        self.renderer.clear_preedit();
        self.dirty = true;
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
