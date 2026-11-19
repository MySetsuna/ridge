//! Shared swap-chain host — Round 3 §4.3 Phase B.
//!
//! Owns the single `wgpu::Surface` bound to the global `<canvas
//! data-rg-host>` element in `+page.svelte`. All `WebGpuPaneBackend`
//! instances funnel their per-frame draw calls through here via
//! [`SurfaceHost::queue_pane`]; one `surface.get_current_texture()` /
//! `queue.submit` / `present` pair runs per frame regardless of pane
//! count.
//!
//! ## Coordinate convention
//!
//! Pane backends accumulate instances in **pane-local device-pixel
//! coordinates** — `cell_xy` is `(col_index * cell_w, row_index * cell_h)`
//! starting from 0,0 at the pane's top-left. The vertex shader in
//! `shaders/cell.wgsl` divides those by `frame.viewport` (a `vec2<f32>`
//! holding `pane.viewport.w` × `pane.viewport.h`) to produce NDC.
//!
//! The mapping from per-pane NDC to the host canvas's actual rect happens
//! at the GPU pipeline level: [`SurfaceHost::queue_pane`] calls
//! `pass.set_viewport(x, y, w, h, 0, 1)` with the pane's scissor rect,
//! and `pass.set_scissor_rect` to clip overdraw at the boundaries. The
//! pane backend stays unaware of where on the host canvas it lives.
//!
//! ## Frame-store protocol
//!
//! Pane passes render into a persistent offscreen texture. The acquired
//! swap-chain texture is only a presentation target, so pane pixels do not
//! depend on WebView2 preserving `LoadOp::Load` contents across frames.
//! Structural invalidation seeds the persistent texture once. Ordinary frames
//! repair only damaged transparent-wallpaper rows before pane drawing;
//! [`end_frame`] then blits the complete frame to the current swap-chain image
//! in one atomic present.


use std::cell::RefCell;
use std::rc::Rc;

#[cfg(target_arch = "wasm32")]
use web_sys::HtmlCanvasElement;

use crate::term::grid::ScrollOp;

use super::backend::{scroll_copy_plan, ScrollCopyResult};
use super::gpu_context::{GpuContext, WALLPAPER_UNIFORM_SIZE};
use super::gpu_limits::validate_surface_extent;
use super::wallpaper::cover_uv_transform;



/// Pane viewport rectangle in **host-canvas device-pixel coordinates**.
/// `is_empty()` is true when the pane is parked-by-clip (pulled to zero
/// width by a splitter drag, or laid out entirely outside the host
/// canvas's bounds). Empty rects are skipped at `queue_pane` so we
/// never call `set_viewport`/`set_scissor_rect` with zero extents
/// (wgpu validation rejects `width == 0 || height == 0`).
#[derive(Copy, Clone, Debug, Default)]
pub struct ScissorRect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl ScissorRect {
    pub const ZERO: ScissorRect = ScissorRect {
        x: 0,
        y: 0,
        w: 0,
        h: 0,
    };

    pub fn is_empty(&self) -> bool {
        self.w == 0 || self.h == 0
    }
}

/// Convert a 0..255 RGBA byte tuple into the `wgpu::Color` form
/// `LoadOp::Clear` expects. wgpu treats the value as linear-space because
/// our surface format is `Bgra8Unorm` (no sRGB encoding at the ROP), so
/// the byte values land on the canvas unchanged — `theme.bg = #1e1e2e`
/// produces pixels at exactly `#1e1e2e`. Same convention as the per-pane
/// `rgba_to_wgpu_color` in `webgpu.rs`; duplicated here to keep the two
/// modules independent.
fn rgba_to_wgpu_color(rgba: [u8; 4]) -> wgpu::Color {
    wgpu::Color {
        r: (rgba[0] as f64) / 255.0,
        g: (rgba[1] as f64) / 255.0,
        b: (rgba[2] as f64) / 255.0,
        a: (rgba[3] as f64) / 255.0,
    }
}

// Keep two swap-chain images available while the persistent frame store is
// recorded. The surface is presentation-only; pane damage never relies on
// swap-chain contents being preserved between frames.
const SURFACE_FRAME_LATENCY: u32 = 2;

const BLIT_SHADER: &str = r#"
struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOutput {
    var positions = array<vec2<f32>, 4>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0, -1.0),
        vec2<f32>(-1.0,  1.0),
        vec2<f32>( 1.0,  1.0),
    );
    var uvs = array<vec2<f32>, 4>(
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 0.0),
    );
    var out: VertexOutput;
    out.position = vec4<f32>(positions[index], 0.0, 1.0);
    out.uv = uvs[index];
    return out;
}

@group(0) @binding(0) var frame_texture: texture_2d<f32>;
@group(0) @binding(1) var frame_sampler: sampler;

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    return textureSample(frame_texture, frame_sampler, input.uv);
}
"#;

const SOLID_SHADER: &str = r#"
struct SolidColor {
    rgba: vec4<f32>,
};

@group(0) @binding(0) var<uniform> color: SolidColor;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    var positions = array<vec2<f32>, 4>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0, -1.0),
        vec2<f32>(-1.0,  1.0),
        vec2<f32>( 1.0,  1.0),
    );
    return vec4<f32>(positions[index], 0.0, 1.0);
}

@fragment
fn fs_main() -> @location(0) vec4<f32> {
    return color.rgba;
}
"#;

fn rgba_uniform_bytes(rgba: [u8; 4]) -> [u8; 16] {
    let mut bytes = [0u8; 16];
    for (index, value) in rgba.into_iter().enumerate() {
        bytes[index * 4..index * 4 + 4].copy_from_slice(&((value as f32) / 255.0).to_le_bytes());
    }
    bytes
}

/// Deterministic initialization: clear the whole frame store so unwritten
/// regions read as the clear color, never uninitialized VRAM (CHG-158).
fn clear_frame_store(device: &wgpu::Device, queue: &wgpu::Queue, view: &wgpu::TextureView, color: wgpu::Color) {
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("ridge-frame-store-clear"),
    });
    {
        let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ridge-frame-store-clear-pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(color),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    }
    queue.submit(Some(encoder.finish()));
}

fn create_frame_target(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ridge-host-frame-store"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

/// GPU handles needed to draw one pane. wgpu handles are reference-counted;
/// keeping cheap clones until `end_frame` lets all panes share one render pass.
struct QueuedPane {
    scissor: ScissorRect,
    bind_group: Rc<wgpu::BindGroup>,
    instance_buffer: Rc<wgpu::Buffer>,
    instance_count: u32,
}

fn create_scroll_scratch(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ridge-host-scroll-scratch"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn create_blit_resources(
    device: &wgpu::Device,
    frame_view: &wgpu::TextureView,
    format: wgpu::TextureFormat,
) -> (
    wgpu::BindGroupLayout,
    wgpu::Sampler,
    wgpu::RenderPipeline,
    wgpu::BindGroup,
) {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("ridge-host-frame-blit-shader"),
        source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(BLIT_SHADER)),
    });
    let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("ridge-host-frame-blit-bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("ridge-host-frame-blit-sampler"),
        mag_filter: wgpu::FilterMode::Nearest,
        min_filter: wgpu::FilterMode::Nearest,
        mipmap_filter: wgpu::MipmapFilterMode::Nearest,
        ..Default::default()
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("ridge-host-frame-blit-pipeline-layout"),
        bind_group_layouts: &[Some(&bind_group_layout)],
        
        immediate_size: 0,
        
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("ridge-host-frame-blit-pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleStrip,
            strip_index_format: None,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: None,
            unclipped_depth: false,
            polygon_mode: wgpu::PolygonMode::Fill,
            conservative: false,
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    });
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("ridge-host-frame-blit-bind-group"),
        layout: &bind_group_layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(frame_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
        ],
    });
    (bind_group_layout, sampler, pipeline, bind_group)
}

fn create_solid_resources(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
) -> (wgpu::Buffer, wgpu::RenderPipeline, wgpu::BindGroup) {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("ridge-host-solid-shader"),
        source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(SOLID_SHADER)),
    });
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("ridge-host-solid-color"),
        size: 16,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("ridge-host-solid-bgl"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    });
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("ridge-host-solid-bind-group"),
        layout: &layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: buffer.as_entire_binding(),
        }],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("ridge-host-solid-pipeline-layout"),
        bind_group_layouts: &[Some(&layout)],
        
        immediate_size: 0,
        
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("ridge-host-solid-pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleStrip,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    });
    (buffer, pipeline, bind_group)
}

/// Process-wide host-canvas swap-chain owner.
pub struct SurfaceHost {
    /// Borrowed reference to the shared GPU stack (device / queue /
    /// pipeline / atlas). Initialised before the host is constructed —
    /// `init` calls `GpuContext::get_or_init_for_canvas().await?` first so all
    /// resources share one Device.
    ctx: Rc<RefCell<GpuContext>>,
    surface: Option<wgpu::Surface<'static>>,
    config: wgpu::SurfaceConfiguration,
    /// Background color used by the seed-clear pass. Updated by
    /// `begin_frame` so theme changes propagate across all panes
    /// uniformly.
    frame_clear_color: wgpu::Color,
    frame_clear_rgba: [u8; 4],
    /// Stable per-workspace render target. Unlike a swap-chain texture, its
    /// contents remain defined across frames and WebView2 compositor churn.
    frame_store: wgpu::Texture,
    frame_store_view: wgpu::TextureView,
    /// Same-sized staging texture for row scrolls. WebGPU copies within one
    /// texture cannot safely overlap, which every one-row terminal scroll does.
    frame_scroll_scratch: wgpu::Texture,
    blit_bind_group_layout: wgpu::BindGroupLayout,
    blit_sampler: wgpu::Sampler,
    blit_pipeline: wgpu::RenderPipeline,
    blit_bind_group: wgpu::BindGroup,
    solid_color_buffer: wgpu::Buffer,
    solid_pipeline: wgpu::RenderPipeline,
    solid_bind_group: wgpu::BindGroup,
    /// The frame store survives ordinary presents, but must be seeded after
    /// allocation, resize, theme/wallpaper/layout invalidation, or surface
    /// recovery. Cleared only after the seed commands are submitted.
    needs_full_seed: bool,
    full_seed_recorded: bool,
    /// Per-frame transients. Populated by `begin_frame`, drained by
    /// `end_frame`. Pane handles are collected first and recorded in one
    /// render pass at frame end. None outside the begin..end window.
    current_frame: Option<wgpu::SurfaceTexture>,
    current_surface_view: Option<wgpu::TextureView>,
    current_encoder: Option<wgpu::CommandEncoder>,
    queued_panes: Vec<QueuedPane>,
    pending_background_damage: Vec<ScissorRect>,
}

impl SurfaceHost {
    /// Construct a new host bound to `canvas`. Per-workspace model
    /// (2026-05-08 refactor): JS creates ONE SurfaceHost per workspace
    /// tab so each tab's canvas keeps its own swap chain. The browser's
    /// compositor preserves the inactive tab's last-painted pixels as
    /// long as the canvas DOM element stays mounted, giving instant
    /// (no-flash) workspace switches.
    ///
    /// The shared `GpuContext` (instance / device / queue / pipeline /
    /// atlas / rasterizer / sampler) stays a process-wide singleton —
    /// only the `Surface` + per-frame transients are per-workspace.
    /// Memory cost: ~14 MiB per workspace at typical resolution
    /// (2 swap-chain textures × RGBA/BGRA × ~4 MP).
    ///
    /// Returns `Err` if WebGPU/WebGL2 adapter or device acquisition fails, or
    /// `instance.create_surface` rejects the canvas. JS surfaces this as an
    /// actionable `WEBGPU_INIT_FAILED`; no panic crosses the wasm boundary.
    #[cfg(target_arch = "wasm32")]
    pub async fn init(canvas: HtmlCanvasElement) -> Result<Rc<RefCell<Self>>, String> {
        let (ctx, surface) = GpuContext::get_or_init_for_canvas(canvas).await?;
        let (surface_format, surface_alpha_mode) = {
            let ctx_b = ctx.borrow();
            (ctx_b.surface_format, ctx_b.surface_alpha_mode)
        };
        // Seed config with size 1×1 — JS calls `resize(w, h, dpr)`
        // synchronously after `init` to apply the real dimensions, so
        // this is just a placeholder that satisfies wgpu's "must
        // configure before get_current_texture" rule.
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: 1,
            height: 1,
            present_mode: wgpu::PresentMode::Fifo,
            color_space: wgpu::SurfaceColorSpace::Srgb,
            // WebGPU prefers premultiplied alpha so compositor-recycled
            // pixels can fall through to the DOM. WebGL2 currently exposes
            // opaque only; choose the mode advertised by its surface.
            alpha_mode: surface_alpha_mode,
            view_formats: vec![],
            // The persistent offscreen frame store owns incremental damage;
            // the acquired surface is only a presentation target. Latency 1
            // therefore adds avoidable CPU/GPU synchronization on integrated
            // GPUs under multi-pane load without preserving any needed pixels.
            desired_maximum_frame_latency: SURFACE_FRAME_LATENCY,
        };
        {
            let ctx_b = ctx.borrow();
            // §A.8 AVD fix: `surface.configure` on a wgpu Surface can
            // raise a Validation Error that — when the validation
            // handler is fatal — escalates to a Rust panic
            // ("Surface does not support the adapter's queue family"
            // on the AVD software-GPU stack). `catch_unwind` traps the
            // panic at the wasm boundary so the JS side gets a real
            // `Err` instead of an unrecoverable `unreachable`
            // (`__rust_panic` → `__rust_abort`). SurfaceHost is then
            // reported as uninitializable, the workspace switches to a
            // graceful error state, and the per-canvas GpuContext
            // (built freshly against THIS canvas's compatible
            // surface) drops on the floor — not silently reused for
            // the next host.
            let configure_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                surface.configure(&ctx_b.device, &config);
            }));
            if let Err(payload) = configure_result {
                let msg = if let Some(s) = payload.downcast_ref::<&str>() {
                    (*s).to_string()
                } else if let Some(s) = payload.downcast_ref::<String>() {
                    s.clone()
                } else {
                    "unknown wgpu surface.configure panic".to_string()
                };
                return Err(format!(
                    "WEBGPU_INIT_FAILED: surface.configure panicked for backend {}: {msg}",
                    ctx_b.backend_name
                ));
            }
        }
        let (
            frame_store,
            frame_store_view,
            frame_scroll_scratch,
            blit_bind_group_layout,
            blit_sampler,
            blit_pipeline,
            blit_bind_group,
            solid_color_buffer,
            solid_pipeline,
            solid_bind_group,
        ) = {
            let ctx_b = ctx.borrow();
            let (frame_store, frame_store_view) =
                create_frame_target(&ctx_b.device, 1, 1, ctx_b.surface_format);
            let (blit_bind_group_layout, blit_sampler, blit_pipeline, blit_bind_group) =
                create_blit_resources(&ctx_b.device, &frame_store_view, ctx_b.surface_format);
            let (solid_color_buffer, solid_pipeline, solid_bind_group) =
                create_solid_resources(&ctx_b.device, ctx_b.surface_format);
            ctx_b
                .queue
                .write_buffer(&solid_color_buffer, 0, &rgba_uniform_bytes([0, 0, 0, 255]));
            (
                frame_store,
                frame_store_view,
                create_scroll_scratch(&ctx_b.device, 1, 1, ctx_b.surface_format),
                blit_bind_group_layout,
                blit_sampler,
                blit_pipeline,
                blit_bind_group,
                solid_color_buffer,
                solid_pipeline,
                solid_bind_group,
            )
        };

        Ok(Rc::new(RefCell::new(Self {
            ctx,
            surface: Some(surface),
            config,
            frame_clear_color: wgpu::Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 1.0,
            },
            frame_clear_rgba: [0, 0, 0, 255],
            frame_store,
            frame_store_view,
            frame_scroll_scratch,
            blit_bind_group_layout,
            blit_sampler,
            blit_pipeline,
            blit_bind_group,
            solid_color_buffer,
            solid_pipeline,
            solid_bind_group,
            needs_full_seed: true,
            full_seed_recorded: false,
            current_frame: None,
            current_surface_view: None,
            current_encoder: None,
            queued_panes: Vec::new(),
            pending_background_damage: Vec::new(),
        })))
    }

    /// Resize the host canvas's swap chain. Called by JS in response to
    /// the host-parent `ResizeObserver` (window resize, sidebar toggle,
    /// DPR change). Idempotent: same `(width_css, height_css, dpr)` is
    /// short-circuited so spurious observer fires don't churn the
    /// surface.
    ///
    /// `width_css` / `height_css` are CSS pixels; backing-pixel size is
    /// `(width_css * dpr, height_css * dpr)`. JS is responsible for
    /// updating `canvas.width / canvas.height` in lockstep so the
    /// surface configure matches the HTML element's allocation.
    pub fn resize(&mut self, width_css: u32, height_css: u32, dpr: f32) -> Result<(), String> {
        let backing_w = ((width_css as f32) * dpr).round().max(1.0) as u32;
        let backing_h = ((height_css as f32) * dpr).round().max(1.0) as u32;
        if self.config.width == backing_w && self.config.height == backing_h {
            return Ok(());
        }
        let (backend_name, max_texture_dimension_2d) = {
            let ctx = self.ctx.borrow();
            (
                ctx.backend_name,
                ctx.device.limits().max_texture_dimension_2d,
            )
        };
        validate_surface_extent(backing_w, backing_h, max_texture_dimension_2d)
            .map_err(|error| format!("WEBGPU_INIT_FAILED: {backend_name} {error}"))?;
        self.config.width = backing_w;
        self.config.height = backing_h;
        // §A.8 AVD fix: same panic-trap as the init-time configure — if
        // the canvas dimensions a JS ResizeObserver reports produce a
        // surface the device's queue family cannot handle, surface
        // reconfiguration will panic and must not propagate past the
        // wasm boundary. Convert it to the same structured
        // `WEBGPU_INIT_FAILED` error the init path uses. Same raw-
        // pointer trick as `begin_frame`: `Ref<Device>` isn't
        // `UnwindSafe` and the closure outlives the temporary Ref.
        {
            let device_ptr: *const wgpu::Device =
                &self.ctx.borrow().device as *const _;
            let configure_result = self.surface.as_ref().map(|surface| {
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    surface.configure(unsafe { &*device_ptr }, &self.config);
                }))
            });
            if let Some(Err(payload)) = configure_result {
                let msg = if let Some(s) = payload.downcast_ref::<&str>() {
                    (*s).to_string()
                } else if let Some(s) = payload.downcast_ref::<String>() {
                    s.clone()
                } else {
                    "unknown wgpu surface.configure panic".to_string()
                };
                let backend = self.ctx.borrow().backend_name;
                return Err(format!(
                    "WEBGPU_INIT_FAILED: surface.configure panicked for backend {backend} during resize: {msg}"
                ));
            }
        }
        let (frame_store, frame_store_view, frame_scroll_scratch) = {
            let ctx = self.ctx.borrow();
            let (frame_store, frame_store_view) =
                create_frame_target(&ctx.device, backing_w, backing_h, ctx.surface_format);
            (
                frame_store,
                frame_store_view,
                create_scroll_scratch(&ctx.device, backing_w, backing_h, ctx.surface_format),
            )
        };
        let blit_bind_group = {
            let ctx = self.ctx.borrow();
            ctx.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ridge-host-frame-blit-bind-group"),
                layout: &self.blit_bind_group_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&frame_store_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.blit_sampler),
                    },
                ],
            })
        };
        self.frame_store = frame_store;
        self.frame_store_view = frame_store_view;
        self.frame_scroll_scratch = frame_scroll_scratch;
        self.blit_bind_group = blit_bind_group;
        clear_frame_store(
            &self.ctx.borrow().device,
            &self.ctx.borrow().queue,
            &self.frame_store_view,
            wgpu::Color::TRANSPARENT,
        );
        self.needs_full_seed = true;
        Ok(())
    }

    /// Mark the persistent frame store for one structural repaint.
    pub fn invalidate(&mut self) {
        self.needs_full_seed = true;
    }

    /// Pixel-copy optimization is legal only inside the scheduler-owned host
    /// transaction. Outside it, Renderer retains the exact row repaint path.
    pub fn is_frame_open(&self) -> bool {
        self.current_encoder.is_some()
    }

    pub(crate) fn gpu_context(&self) -> Rc<RefCell<GpuContext>> {
        self.ctx.clone()
    }

    /// Let the scheduler replay every visible pane when an internal surface
    /// recovery requested a seed without going through JS invalidation.
    pub fn needs_full_seed(&self) -> bool {
        self.needs_full_seed
    }

    /// Current swap-chain backing-pixel width, used by JS to clamp
    /// per-pane scissor rects before forwarding them to the renderer.
    pub fn width(&self) -> u32 {
        self.config.width
    }

    /// Current swap-chain backing-pixel height — paired with `width`.
    pub fn height(&self) -> u32 {
        self.config.height
    }

    /// Begin one host frame: acquire a swap-chain texture and create the
    /// per-frame encoder. Subsequent `queue_pane` calls enqueue draws for
    /// this encoder; `end_frame` records, finishes + submits +
    /// presents.
    ///
    /// Returns `false` on surface-lost / outdated — the caller (JS RAF
    /// loop) skips the rest of the frame and the next tick retries.
    /// `theme_bg` is the 4-byte RGBA seed color for the frame-store pass.
    pub fn begin_frame(&mut self, theme_bg: [u8; 4]) -> bool {
        self.full_seed_recorded = false;
        self.queued_panes.clear();
        self.pending_background_damage.clear();
        if self.current_frame.is_some() {
            // Stale frame from a previous tick that never ended (likely
            // a JS bug). Drop the transients and start fresh — better
            // than panicking inside a swap-chain double-acquire.
            self.current_encoder = None;
            self.current_surface_view = None;
            self.current_frame = None;
        }
        if theme_bg != self.frame_clear_rgba {
            self.frame_clear_rgba = theme_bg;
            self.needs_full_seed = true;
            self.ctx.borrow().queue.write_buffer(
                &self.solid_color_buffer,
                0,
                &rgba_uniform_bytes(theme_bg),
            );
        }
        self.frame_clear_color = rgba_to_wgpu_color(theme_bg);

        // Reset the global frame-written mask so all atlas layers are
        // available for writing in this new frame, then apply any deferred
        // atlas invalidation (resize/reflow/font change). Doing the clear HERE
        // — at the frame boundary, with no pane having cited a layer yet — is
        // what makes resetting `next_free_layer` safe; doing it mid-frame
        // (where `invalidate_atlas` is actually called from) clobbers sibling
        // panes' recorded draws (the switch garble) or starves the fresh-layer
        // pointer (the flicker).
        {
            let mut ctx = self.ctx.borrow_mut();
            ctx.reset_frame_written();
            ctx.apply_pending_invalidate();
        }

        let acquire = self
            .surface
            .as_ref()
            .map(|surface| surface.get_current_texture());
        let frame = match acquire {
            None => None,
            Some(wgpu::CurrentSurfaceTexture::Success(f))
            | Some(wgpu::CurrentSurfaceTexture::Suboptimal(f)) => Some(f),
            Some(wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost) => {
                
                return false;
            }
            Some(_) => return false,
        };
        let surface_view = frame
            .as_ref()
            .map(|frame| frame.texture.create_view(&wgpu::TextureViewDescriptor::default()));
        let mut encoder =
            self.ctx
                .borrow()
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("ridge-host-frame-encoder"),
                });

        // Wallpaper UV/background data is tiny and is refreshed for every
        // acquired frame because dirty-row repair may consume it even when no
        // structural seed is required.
        let mut seed_recorded = false;
        {
            let ctx = self.ctx.borrow();
            if ctx.has_wallpaper() {
                let (surf_w, surf_h) = (self.config.width, self.config.height);
                let wp = ctx.wallpaper.as_ref().unwrap();
                let uv = cover_uv_transform(surf_w, surf_h, wp.img_w, wp.img_h);
                let mut bytes = [0u8; WALLPAPER_UNIFORM_SIZE as usize];
                bytes[0..4].copy_from_slice(&uv.scale[0].to_le_bytes());
                bytes[4..8].copy_from_slice(&uv.scale[1].to_le_bytes());
                bytes[8..12].copy_from_slice(&uv.offset[0].to_le_bytes());
                bytes[12..16].copy_from_slice(&uv.offset[1].to_le_bytes());
                let bg = self.frame_clear_color;
                bytes[16..20].copy_from_slice(&(bg.r as f32).to_le_bytes());
                bytes[20..24].copy_from_slice(&(bg.g as f32).to_le_bytes());
                bytes[24..28].copy_from_slice(&(bg.b as f32).to_le_bytes());
                bytes[28..32].copy_from_slice(&ctx.wallpaper_opacity.to_le_bytes());
                ctx.queue.write_buffer(&ctx.wallpaper_uniform, 0, &bytes);

                if self.needs_full_seed {
                    let bg_group = ctx.wallpaper_bind_group.as_ref().unwrap();
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("ridge-host-wallpaper-seed-pass"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &self.frame_store_view,
                            resolve_target: None,
                            depth_slice: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Load,
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: None,
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    pass.set_pipeline(&ctx.wallpaper_pipeline);
                    pass.set_bind_group(0, bg_group, &[]);
                    pass.draw(0..4, 0..1);
                    seed_recorded = true;
                }
            } else if self.needs_full_seed {
                let mut _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("ridge-host-seed-clear-pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.frame_store_view,
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(self.frame_clear_color),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                seed_recorded = true;
            }
        }
        self.full_seed_recorded = seed_recorded;
        self.current_frame = frame;
        self.current_surface_view = surface_view;
        self.current_encoder = Some(encoder);
        true
    }

    /// Queue restoration of the exact compositor background beneath damaged
    /// transparent cells. The regions are recorded in one pass at frame end.
    pub fn repair_background_damage(&mut self, rects: &[ScissorRect]) {
        if rects.is_empty() {
            return;
        }
        if self.current_encoder.is_none() {
            return;
        }
        self.pending_background_damage
            .extend(rects.iter().copied().filter(|rect| !rect.is_empty()));
    }

    fn record_background_damage(&mut self, encoder: &mut wgpu::CommandEncoder) {
        let rects = std::mem::take(&mut self.pending_background_damage);
        if rects.is_empty() {
            return;
        }
        let ctx = self.ctx.borrow();
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ridge-host-wallpaper-damage-pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.frame_store_view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        if let Some(bg_group) = ctx.wallpaper_bind_group.as_ref() {
            pass.set_pipeline(&ctx.wallpaper_pipeline);
            pass.set_bind_group(0, bg_group, &[]);
        } else {
            pass.set_pipeline(&self.solid_pipeline);
            pass.set_bind_group(0, &self.solid_bind_group, &[]);
        }
        pass.set_viewport(
            0.0,
            0.0,
            self.config.width as f32,
            self.config.height as f32,
            0.0,
            1.0,
        );
        for rect in rects {
            let x = rect.x.min(self.config.width);
            let y = rect.y.min(self.config.height);
            let w = rect.w.min(self.config.width - x);
            let h = rect.h.min(self.config.height - y);
            if w == 0 || h == 0 {
                continue;
            }
            pass.set_scissor_rect(x, y, w, h);
            pass.draw(0..4, 0..1);
        }
    }

    /// Move one pane's already-composited terminal rows inside the persistent
    /// frame store. Fractional-DPR rows use absolute rounded boundaries; only
    /// equal-height source/destination pairs are copied. The result names every
    /// row the renderer must repaint, and any host/encoder failure fails closed
    /// to the complete logical scroll region.
    pub fn scroll_pane(
        &mut self,
        viewport: ScissorRect,
        scroll: ScrollOp,
        cell_h_css: f32,
        dpr: f32,
    ) -> ScrollCopyResult {
        if viewport.is_empty() || scroll.count == 0 {
            return ScrollCopyResult::repaint_all(scroll);
        }
        let (Some(viewport_right), Some(viewport_bottom)) = (
            viewport.x.checked_add(viewport.w),
            viewport.y.checked_add(viewport.h),
        ) else {
            return ScrollCopyResult::repaint_all(scroll);
        };
        if viewport_right > self.config.width || viewport_bottom > self.config.height {
            return ScrollCopyResult::repaint_all(scroll);
        }
        let Some(plan) = scroll_copy_plan(scroll, cell_h_css, dpr, viewport.h) else {
            return ScrollCopyResult::repaint_all(scroll);
        };
        if plan.copies.is_empty() {
            return ScrollCopyResult::new(plan.repaint_rows);
        }
        let Some(encoder) = self.current_encoder.as_mut() else {
            return ScrollCopyResult::repaint_all(scroll);
        };
        for copy in &plan.copies {
            encoder.copy_texture_to_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.frame_store,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: viewport.x,
                        y: viewport.y + copy.source_y,
                        z: 0,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyTextureInfo {
                    texture: &self.frame_scroll_scratch,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: viewport.x,
                        y: viewport.y + copy.source_y,
                        z: 0,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::Extent3d {
                    width: viewport.w,
                    height: copy.height,
                    depth_or_array_layers: 1,
                },
            );
        }
        for copy in &plan.copies {
            encoder.copy_texture_to_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.frame_scroll_scratch,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: viewport.x,
                        y: viewport.y + copy.source_y,
                        z: 0,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyTextureInfo {
                    texture: &self.frame_store,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: viewport.x,
                        y: viewport.y + copy.destination_y,
                        z: 0,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::Extent3d {
                    width: viewport.w,
                    height: copy.height,
                    depth_or_array_layers: 1,
                },
            );
        }
        ScrollCopyResult::new(plan.repaint_rows)
    }

    /// Queue one pane's draw handles for the shared frame pass.
    ///
    /// The full-surface seed and background-damage passes run before this
    /// pass. Empty / out-of-bounds scissors are no-ops — wgpu validation
    /// rejects zero-extent viewports.
    pub fn queue_pane(
        &mut self,
        scissor: ScissorRect,
        bind_group: &Rc<wgpu::BindGroup>,
        instance_buffer: &Rc<wgpu::Buffer>,
        instance_count: u32,
    ) {
        if instance_count == 0 || self.current_encoder.is_none() || scissor.is_empty() {
            return;
        }
        // Clamp scissor to swap-chain dimensions to avoid wgpu validation errors
        let x = scissor.x.min(self.config.width);
        let y = scissor.y.min(self.config.height);
        let w = scissor.w.min(self.config.width - x);
        let h = scissor.h.min(self.config.height - y);

        if w == 0 || h == 0 {
            return;
        }
        self.queued_panes.push(QueuedPane {
            scissor: ScissorRect { x, y, w, h },
            bind_group: bind_group.clone(),
            instance_buffer: instance_buffer.clone(),
            instance_count,
        });
    }

    /// Upload a new wallpaper image and enable the wallpaper path in
    /// `begin_frame`. `rgba` must be packed RGBA8, row-major. The call
    /// also triggers `invalidate` so the next frame's seed pass redraws
    /// the wallpaper immediately.
    pub fn set_wallpaper(&mut self, rgba: &[u8], w: u32, h: u32, opacity: f32) {
        self.ctx.borrow_mut().set_wallpaper(rgba, w, h, opacity);
        self.invalidate();
    }

    /// Remove the active wallpaper and fall back to the plain colour
    /// `LoadOp::Clear` path. Also triggers `invalidate`.
    pub fn clear_wallpaper(&mut self) {
        self.ctx.borrow_mut().clear_wallpaper();
        self.invalidate();
    }

    /// Finish the encoder, submit, present. Resets transients so the
    /// next `begin_frame` starts cleanly. No-op if `begin_frame` was
    /// never called or already returned `false` (surface lost).
    pub fn end_frame(&mut self) {
        let queued_panes = std::mem::take(&mut self.queued_panes);
        let encoder = match self.current_encoder.take() {
            Some(e) => e,
            None => return,
        };
        let frame = self.current_frame.take();
        let surface_view = self.current_surface_view.take();
        {
            let mut encoder = encoder;
            self.record_background_damage(&mut encoder);
            if !queued_panes.is_empty() {
                let ctx = self.ctx.borrow();
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("ridge-host-pane-pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.frame_store_view,
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                for pane in &queued_panes {
                    pass.set_viewport(
                        pane.scissor.x as f32,
                        pane.scissor.y as f32,
                        pane.scissor.w as f32,
                        pane.scissor.h as f32,
                        0.0,
                        1.0,
                    );
                    pass.set_scissor_rect(
                        pane.scissor.x,
                        pane.scissor.y,
                        pane.scissor.w,
                        pane.scissor.h,
                    );
                    pass.set_pipeline(&ctx.cell_pipeline);
                    pass.set_bind_group(0, &*pane.bind_group, &[]);
                    pass.set_vertex_buffer(0, pane.instance_buffer.slice(..));
                    pass.draw(0..4, 0..pane.instance_count);
                }
                drop(pass);
                drop(ctx);
            }
            if let Some(surface_view) = surface_view.as_ref() {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ridge-host-frame-blit-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: surface_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(self.frame_clear_color),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.blit_pipeline);
            pass.set_bind_group(0, &self.blit_bind_group, &[]);
            pass.draw(0..4, 0..1);
            drop(pass);
            }
            self.ctx.borrow().queue.submit(Some(encoder.finish()));
        }
        if self.full_seed_recorded {
            self.needs_full_seed = false;
            self.full_seed_recorded = false;
        }
        if let Some(frame) = frame {
            self.ctx.borrow().queue.present(frame);
        }
    }

    /// Native eframe host (CHG-143): persistent offscreen frame store, no
    /// swap chain - egui samples the frame store texture directly.
    pub fn init_offscreen(
        ctx: Rc<RefCell<GpuContext>>,
        width_css: u32,
        height_css: u32,
        dpr: f32,
    ) -> Result<Rc<RefCell<Self>>, String> {
        let (surface_format, surface_alpha_mode) = {
            let ctx_b = ctx.borrow();
            (ctx_b.surface_format, ctx_b.surface_alpha_mode)
        };
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: 1,
            height: 1,
            present_mode: wgpu::PresentMode::Fifo,
            color_space: wgpu::SurfaceColorSpace::Srgb,
            alpha_mode: surface_alpha_mode,
            view_formats: vec![],
            desired_maximum_frame_latency: SURFACE_FRAME_LATENCY,
        };
        let (
            frame_store,
            frame_store_view,
            frame_scroll_scratch,
            blit_bind_group_layout,
            blit_sampler,
            blit_pipeline,
            blit_bind_group,
            solid_color_buffer,
            solid_pipeline,
            solid_bind_group,
        ) = {
            let ctx_b = ctx.borrow();
            let (frame_store, frame_store_view) =
                create_frame_target(&ctx_b.device, 1, 1, ctx_b.surface_format);
            let (blit_bind_group_layout, blit_sampler, blit_pipeline, blit_bind_group) =
                create_blit_resources(&ctx_b.device, &frame_store_view, ctx_b.surface_format);
            let (solid_color_buffer, solid_pipeline, solid_bind_group) =
                create_solid_resources(&ctx_b.device, ctx_b.surface_format);
            ctx_b
                .queue
                .write_buffer(&solid_color_buffer, 0, &rgba_uniform_bytes([0, 0, 0, 255]));
            (
                frame_store,
                frame_store_view,
                create_scroll_scratch(&ctx_b.device, 1, 1, ctx_b.surface_format),
                blit_bind_group_layout,
                blit_sampler,
                blit_pipeline,
                blit_bind_group,
                solid_color_buffer,
                solid_pipeline,
                solid_bind_group,
            )
        };
        let host = Rc::new(RefCell::new(Self {
            ctx,
            surface: None,
            config,
            frame_clear_color: wgpu::Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 1.0,
            },
            frame_clear_rgba: [0, 0, 0, 255],
            frame_store,
            frame_store_view,
            frame_scroll_scratch,
            blit_bind_group_layout,
            blit_sampler,
            blit_pipeline,
            blit_bind_group,
            solid_color_buffer,
            solid_pipeline,
            solid_bind_group,
            needs_full_seed: true,
            full_seed_recorded: false,
            current_frame: None,
            current_surface_view: None,
            current_encoder: None,
            queued_panes: Vec::new(),
            pending_background_damage: Vec::new(),
        }));
        host.borrow_mut().resize(width_css, height_css, dpr)?;
        Ok(host)
    }

    /// Persistent offscreen frame target (egui native-texture bridge).
    pub fn frame_store_view(&self) -> &wgpu::TextureView {
        &self.frame_store_view
    }

    /// Frame store texture (GPU readback evidence path).
    pub fn frame_store(&self) -> &wgpu::Texture {
        &self.frame_store
    }

    /// Backing-pixel size of the frame store.
    pub fn texture_size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }
}
