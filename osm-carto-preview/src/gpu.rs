//! GPU tile rasterization via wgpu + vello (feature `gpu`).
//!
//! Backend policy: prefer Vulkan, then DX12/Metal, then GL. Every adapter that
//! wgpu can enumerate is logged, the chosen one is logged with its Vulkan API
//! version/driver, and any failure (adapter request, device request, shader
//! init, smoke render) falls through to the next candidate. When nothing
//! works the caller keeps the CPU path, so `--gpu auto` is always safe.

use std::sync::Arc;

use anyhow::{Context, Result};
use parking_lot::Mutex;
use vello::peniko::{Color, Fill};
use vello::wgpu;
use vello::{kurbo, AaConfig, AaSupport, RenderParams, Renderer as VelloRenderer, Scene};

use crate::render::{CapKind, GpuMode, JoinKind, PaintCmd};

/// What the user asked for on the command line lives in
/// [`crate::render::GpuMode`] — Auto (Vulkan first), Vulkan-only, or Off.

pub struct GpuContext {
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: Mutex<VelloRenderer>,
    info: wgpu::AdapterInfo,
}

impl GpuContext {
    /// Human readable one-liner for logs.
    pub fn describe(&self) -> String {
        format!(
            "{} ({:?}, {:?}, driver {})",
            self.info.name, self.info.backend, self.info.device_type, self.info.driver_info
        )
    }

    /// Rasterize a command list into an RGBA8 buffer of `size × size` pixels.
    pub fn render(&self, cmds: &[PaintCmd], size: u32) -> Result<Vec<u8>> {
        let mut scene = Scene::new();
        for cmd in cmds {
            encode_cmd(&mut scene, cmd);
        }

        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("tile-target"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::STORAGE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        let params = RenderParams {
            base_color: Color::from_rgba8(0, 0, 0, 0),
            width: size,
            height: size,
            antialiasing_method: AaConfig::Area,
        };
        {
            let mut renderer = self.renderer.lock();
            renderer
                .render_to_texture(&self.device, &self.queue, &scene, &view, &params)
                .context("vello render_to_texture")?;
        }

        let bytes_per_row = size * 4;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("tile-readback"),
            size: u64::from(bytes_per_row) * u64::from(size),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("tile-readback"),
            });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: Some(size),
                },
            },
            wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);

        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .context("device poll")?;

        let mapped = slice.get_mapped_range().context("map buffer range")?;
        let pixels = mapped.to_vec();
        drop(mapped);
        buffer.unmap();
        Ok(pixels)
    }
}

fn encode_cmd(scene: &mut Scene, cmd: &PaintCmd) {
    let mut path = kurbo::BezPath::new();
    let Some(&(x0, y0)) = cmd.points.first() else {
        return;
    };
    path.move_to((f64::from(x0), f64::from(y0)));
    for &(x, y) in &cmd.points[1..] {
        path.line_to((f64::from(x), f64::from(y)));
    }
    if cmd.closed {
        path.close_path();
    }

    let color = Color::from_rgba8(
        ((cmd.color >> 16) & 0xff) as u8,
        ((cmd.color >> 8) & 0xff) as u8,
        (cmd.color & 0xff) as u8,
        (cmd.alpha * 255.0).round().clamp(0.0, 255.0) as u8,
    );

    if cmd.width <= 0.0 {
        scene.fill(
            Fill::NonZero,
            kurbo::Affine::IDENTITY,
            color,
            None,
            &path,
        );
        return;
    }

    let mut stroke = kurbo::Stroke::new(f64::from(cmd.width));
    stroke.join = match cmd.join {
        JoinKind::Bevel => kurbo::Join::Bevel,
        JoinKind::Round => kurbo::Join::Round,
    };
    match cmd.cap {
        CapKind::Butt => {
            stroke.start_cap = kurbo::Cap::Butt;
            stroke.end_cap = kurbo::Cap::Butt;
        }
        CapKind::Round => {
            stroke.start_cap = kurbo::Cap::Round;
            stroke.end_cap = kurbo::Cap::Round;
        }
    }
    if let Some(dash) = &cmd.dash {
        stroke.dash_pattern = dash.iter().map(|&d| f64::from(d)).collect();
        stroke.dash_offset = 0.0;
    }
    scene.stroke(&stroke, kurbo::Affine::IDENTITY, color, None, &path);
}

/// Enumerate adapters, pick the best backend/device, and initialize vello.
/// Returns `None` (after logging why) when no GPU path is usable.
pub fn detect(mode: GpuMode) -> Option<GpuContext> {
    if mode == GpuMode::Off {
        return None;
    }

    let backends = match mode {
        GpuMode::Vulkan => wgpu::Backends::VULKAN,
        _ => backends_from_env(),
    };

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });

    let adapters = pollster::block_on(instance.enumerate_adapters(backends));
    tracing::info!(
        count = adapters.len(),
        ?backends,
        "enumerating GPU adapters"
    );
    for adapter in &adapters {
        let info = adapter.get_info();
        let downlevel = adapter.get_downlevel_capabilities();
        tracing::info!(
            name = %info.name,
            backend = ?info.backend,
            device_type = ?info.device_type,
            driver = %info.driver,
            driver_info = %info.driver_info,
            "found adapter (compute shaders: {})",
            downlevel.flags.contains(wgpu::DownlevelFlags::COMPUTE_SHADERS)
        );
    }

    let mut ranked: Vec<&wgpu::Adapter> = adapters.iter().collect();
    ranked.sort_by_key(|a| {
        let info = a.get_info();
        (backend_rank(info.backend), device_rank(info.device_type))
    });

    for adapter in ranked {
        let info = adapter.get_info();
        let (device, queue) = match pollster::block_on(
            adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("osm-carto-gpu"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                ..wgpu::DeviceDescriptor::default()
            }),
        ) {
            Ok(pair) => pair,
            Err(err) => {
                tracing::warn!(?err, name = %info.name, backend = ?info.backend, "device request failed");
                continue;
            }
        };

        let mut opts = vello::RendererOptions {
            use_cpu: false,
            antialiasing_support: AaSupport {
                area: true,
                msaa8: false,
                msaa16: false,
            },
            ..vello::RendererOptions::default()
        };
        opts.pipeline_cache = None;

        let renderer = match VelloRenderer::new(&device, opts) {
            Ok(r) => r,
            Err(err) => {
                tracing::warn!(?err, name = %info.name, backend = ?info.backend, "vello init failed");
                continue;
            }
        };

        let ctx = GpuContext {
            device,
            queue,
            renderer: Mutex::new(renderer),
            info: info.clone(),
        };

        // Smoke test: make sure a trivial scene actually rasterizes end to end.
        let probe = PaintCmd {
            points: Arc::new(vec![(0.0, 0.0), (32.0, 0.0), (32.0, 32.0), (0.0, 32.0)]),
            closed: true,
            color: 0x00ff00,
            alpha: 1.0,
            width: 0.0,
            cap: CapKind::Butt,
            join: JoinKind::Bevel,
            dash: None,
        };
        if let Err(err) = ctx.render(std::slice::from_ref(&probe), 64) {
            tracing::warn!(?err, name = %info.name, backend = ?info.backend, "GPU smoke render failed");
            continue;
        }

        tracing::info!(adapter = %ctx.describe(), "GPU rendering enabled");
        return Some(ctx);
    }

    None
}

fn backends_from_env() -> wgpu::Backends {
    match std::env::var("WGPU_BACKEND").ok().as_deref() {
        Some("vulkan") => wgpu::Backends::VULKAN,
        Some("dx12") => wgpu::Backends::DX12,
        Some("gl") => wgpu::Backends::GL,
        Some("metal") => wgpu::Backends::METAL,
        _ => wgpu::Backends::all(),
    }
}

fn backend_rank(b: wgpu::Backend) -> u8 {
    match b {
        wgpu::Backend::Vulkan => 0,
        wgpu::Backend::Dx12 | wgpu::Backend::Metal => 1,
        wgpu::Backend::Gl => 2,
        _ => 3,
    }
}

fn device_rank(t: wgpu::DeviceType) -> u8 {
    match t {
        wgpu::DeviceType::DiscreteGpu => 0,
        wgpu::DeviceType::IntegratedGpu => 1,
        wgpu::DeviceType::VirtualGpu => 2,
        wgpu::DeviceType::Cpu => 3,
        _ => 4,
    }
}
