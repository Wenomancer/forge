//! Headless GPU renderer (wgpu: Metal on macOS, Vulkan/DX12 elsewhere).

use crate::build::Built;
use anyhow::{Context, Result, anyhow};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use image::RgbaImage;
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct Vtx {
    pos: [f32; 3],
    nrm: [f32; 3],
    col: [f32; 3],
    mr: [f32; 2],
    emis: [f32; 3],
    bary: [f32; 3],
    kind: f32,
    uv: [f32; 2],
    /// texture layer (-1: none) and alpha cutoff
    tl: [f32; 2],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct Uniforms {
    view_proj: [[f32; 4]; 4],
    light_vp: [[f32; 4]; 4],
    cam_pos: [f32; 4],
    cam_fwd: [f32; 4],
    key_dir: [f32; 4],
    p0: [f32; 4],
    p1: [f32; 4],
    p2: [f32; 4],
    bg: [f32; 4],
    /// xyz key light colour, w environment strength
    p3: [f32; 4],
}

/// A lighting setup other than the studio default (training data: varied light narrows the gap to photos).
#[derive(Clone, Copy, Debug)]
pub struct Light {
    /// towards the key light (world)
    pub dir: Vec3,
    /// key intensity (studio: 2.8)
    pub power: f32,
    /// key colour (studio: 1.0, 0.96, 0.90)
    pub color: Vec3,
    /// fill, rim and environment strength (studio: 1)
    pub env: f32,
}

const COLOR_FMT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const DEPTH_FMT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const MSAA: u32 = 4;
/// Background in display (sRGB) space.
pub const BG_SRGB: [f32; 3] = [0.69, 0.71, 0.74];

pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipe: wgpu::RenderPipeline,
    pipe_shadow: wgpu::RenderPipeline,
    bgl: wgpu::BindGroupLayout,
    bgl_shadow: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    tex_sampler: wgpu::Sampler,
    pub adapter_name: String,
}

pub struct SceneGpu {
    vbuf: wgpu::Buffer,
    /// the scene's textures as one array (a 1x1 blank layer when there are none)
    _tex: wgpu::Texture,
    tex_view: wgpu::TextureView,
    n_obj: u32,
    n_total: u32,
    pub bmin: Vec3,
    pub bmax: Vec3,
    pub ground_y: f32,
    pub grid_minor: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub eye: Vec3,
    pub target: Vec3,
    pub up: Vec3,
    /// Some((half_w, half_h)) for orthographic
    pub ortho: Option<(f32, f32)>,
    pub fov_y: f32,
    pub near: f32,
    pub far: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Opts {
    pub mode: u32,
    pub wire: bool,
    pub grid: bool,
    pub exposure: f32,
    /// Transparent background; the ground only keeps the shadow at this opacity (0 = no shadow).
    pub transparent: Option<f32>,
    /// None: the studio light
    pub light: Option<Light>,
}

fn look_at(eye: Vec3, target: Vec3, up: Vec3) -> Mat4 {
    glam::camera::rh::view::look_at_mat4(eye, target, up)
}

/// WebGPU convention: NDC z in [0, 1], y up.
fn ortho_proj(l: f32, r: f32, b: f32, t: f32, near: f32, far: f32) -> Mat4 {
    glam::camera::rh::proj::directx::orthographic(l, r, b, t, near, far)
}

fn persp_proj(fov_y: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
    glam::camera::rh::proj::directx::perspective(fov_y, aspect, near, far)
}

fn tex_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2Array,
            multisampled: false,
        },
        count: None,
    }
}

fn smp_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

/// Mip levels of a w x h texture as `tex::mips` makes them (down to 1 pixel on the short side).
fn mip_count(w: u32, h: u32) -> u32 {
    let (mut w, mut h, mut n) = (w, h, 1);
    while w > 1 && h > 1 {
        w /= 2;
        h /= 2;
        n += 1;
    }
    n
}

fn srgb_to_lin(c: f32) -> f32 {
    crate::build::srgb_to_linear(c)
}

fn lin_to_srgb(c: f32) -> f32 {
    if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// The multisample resolve leaves edge pixels premultiplied (object samples over transparent
/// black); PNG wants straight alpha. Divide in linear space, where the resolve averaged.
fn unpremultiply(px: &mut [u8]) {
    for p in px.chunks_exact_mut(4) {
        let a = p[3];
        if a == 0 || a == 255 {
            continue;
        }
        let af = a as f32 / 255.0;
        for c in &mut p[..3] {
            let l = srgb_to_lin(*c as f32 / 255.0) / af;
            *c = (lin_to_srgb(l.min(1.0)) * 255.0).round() as u8;
        }
    }
}

impl Renderer {
    pub fn new() -> Result<Self> {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::PRIMARY;
        let instance = wgpu::Instance::new(desc);
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: None,
            apply_limit_buckets: false,
        }))
        .map_err(|e| anyhow!("no GPU adapter: {e}"))?;
        let adapter_name = adapter.get_info().name;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("forge"),
            ..Default::default()
        }))
        .context("request GPU device")?;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("forge shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let ubo_entry = wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("main bgl"),
            entries: &[
                ubo_entry,
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
                tex_entry(3),
                smp_entry(4),
            ],
        });
        let bgl_shadow = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow bgl"),
            entries: &[ubo_entry, tex_entry(3), smp_entry(4)],
        });
        let vlayout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vtx>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![
                0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x2,
                4 => Float32x3, 5 => Float32x3, 6 => Float32, 7 => Float32x2, 8 => Float32x2
            ],
        };
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("main pl"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        let pl_shadow = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shadow pl"),
            bind_group_layouts: &[Some(&bgl_shadow)],
            immediate_size: 0,
        });
        let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("main"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(vlayout.clone())],
            },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FMT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: MSAA, mask: !0, alpha_to_coverage_enabled: false },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: COLOR_FMT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let pipe_shadow = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shadow"),
            layout: Some(&pl_shadow),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_shadow"),
                compilation_options: Default::default(),
                buffers: &[Some(vlayout)],
            },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FMT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: wgpu::DepthBiasState { constant: 2, slope_scale: 2.5, clamp: 0.0 },
            }),
            multisample: wgpu::MultisampleState::default(),
            // alpha-cut cards cast shadows only where they are not holes
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_shadow"),
                compilation_options: Default::default(),
                targets: &[],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let tex_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("texture sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        Ok(Renderer { device, queue, pipe, pipe_shadow, bgl, bgl_shadow, sampler, tex_sampler, adapter_name })
    }

    /// All of a scene's textures as one 2D array with coverage-keeping mips.
    fn textures(&self, b: &Built) -> (wgpu::Texture, wgpu::TextureView) {
        let (w, h, layers, levels) = match b.textures.first() {
            Some(t) => (t.w, t.h, b.textures.len() as u32, mip_count(t.w, t.h)),
            None => (1, 1, 1, 1),
        };
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("scene textures"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: layers },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: COLOR_FMT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let write = |level: u32, layer: u32, lw: u32, lh: u32, px: &[u8]| {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: level, origin: wgpu::Origin3d { x: 0, y: 0, z: layer }, aspect: wgpu::TextureAspect::All },
                px,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * lw), rows_per_image: Some(lh) },
                wgpu::Extent3d { width: lw, height: lh, depth_or_array_layers: 1 },
            );
        };
        if b.textures.is_empty() {
            write(0, 0, 1, 1, &[255, 255, 255, 255]);
        }
        for (k, t) in b.textures.iter().enumerate() {
            write(0, k as u32, t.w, t.h, &t.rgba);
            for (li, (lw, lh, px)) in crate::tex::mips(&t.rgba, t.w, t.h, t.cut).into_iter().enumerate() {
                if (li as u32 + 1) < levels {
                    write(li as u32 + 1, k as u32, lw, lh, &px);
                }
            }
        }
        let view = tex.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
        (tex, view)
    }

    pub fn upload(&self, b: &Built) -> SceneGpu {
        self.upload_with(b, &b.rest(), None)
    }

    /// Upload a posed scene; `frame` overrides the bounds used for camera, ground and grid
    /// (pass the union over all frames so an animation keeps a steady camera).
    pub fn upload_with(&self, b: &Built, worlds: &[glam::Mat4], frame: Option<(Vec3, Vec3)>) -> SceneGpu {
        let mut v: Vec<Vtx> = Vec::new();
        let world = b.world_meshes_with(worlds);
        let bary = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        for (m, mat, _) in &world {
            let mt = &b.mats[*mat];
            let emis = (mt.emit * mt.glow).to_array();
            for t in m.idx.chunks_exact(3) {
                for k in 0..3 {
                    let i = t[k] as usize;
                    v.push(Vtx {
                        pos: m.pos[i].to_array(),
                        nrm: m.nrm[i].to_array(),
                        col: if m.has_col() { (mt.color * m.col[i]).to_array() } else { mt.color.to_array() },
                        mr: [mt.metal, mt.rough],
                        emis,
                        bary: bary[k],
                        kind: 0.0,
                        uv: if m.has_uv() { m.uv[i].to_array() } else { [-1e4, -1e4] },
                        tl: match mt.tex {
                            Some(k) if m.has_uv() => [k as f32, mt.cut.unwrap_or(0.5)],
                            _ => [-1.0, 0.0],
                        },
                    });
                }
            }
        }
        let (bmin, bmax) = frame.or_else(|| b.bounds_with(worlds)).unwrap_or((Vec3::splat(-0.5), Vec3::splat(0.5)));
        let size = (bmax - bmin).max_element().max(1e-3);
        let ground_y = if bmin.y < -0.01 * size { bmin.y } else { 0.0 };
        let n_obj = v.len() as u32;
        let c = (bmin + bmax) * 0.5;
        let r = ((bmax - bmin).length() * 0.5).max(0.05);
        let gh = r * 6.0;
        let corners = [
            Vec3::new(c.x - gh, ground_y, c.z - gh),
            Vec3::new(c.x + gh, ground_y, c.z - gh),
            Vec3::new(c.x + gh, ground_y, c.z + gh),
            Vec3::new(c.x - gh, ground_y, c.z + gh),
        ];
        for &i in &[0usize, 2, 1, 0, 3, 2] {
            v.push(Vtx {
                pos: corners[i].to_array(),
                nrm: [0.0, 1.0, 0.0],
                col: [0.0; 3],
                mr: [0.0, 1.0],
                emis: [0.0; 3],
                bary: [1.0, 1.0, 1.0],
                kind: 1.0,
                uv: [0.0, 0.0],
                tl: [-1.0, 0.0],
            });
        }
        let vbuf = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("vertices"),
            contents: bytemuck::cast_slice(&v),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let grid_minor = if size <= 0.3 {
            0.01
        } else if size <= 3.0 {
            0.1
        } else if size <= 30.0 {
            1.0
        } else {
            10.0
        };
        let (_tex, tex_view) = self.textures(b);
        SceneGpu { vbuf, _tex, tex_view, n_obj, n_total: v.len() as u32, bmin, bmax, ground_y, grid_minor }
    }

    pub fn render(&self, sc: &SceneGpu, cam: &Camera, w: u32, h: u32, o: &Opts) -> Result<RgbaImage> {
        let dev = &self.device;
        let c = (sc.bmin + sc.bmax) * 0.5;
        let r = ((sc.bmax - sc.bmin).length() * 0.5).max(0.05);
        // light
        let lt = o.light.unwrap_or(Light { dir: KEY_LIGHT, power: 2.8, color: Vec3::new(1.0, 0.96, 0.90), env: 1.0 });
        let key = lt.dir.normalize_or(KEY_LIGHT.normalize());
        // sprites: shadows come from a steeper light, so the ground shadow stays short and fits in the cell
        // (a chosen light casts its own shadows)
        let sun = if o.transparent.is_some() && o.light.is_none() { SPRITE_SHADOW_LIGHT.normalize() } else { key };
        let lr = r * 2.2;
        let lc = Vec3::new(c.x, (c.y + sc.ground_y) * 0.5, c.z);
        let lview = look_at(lc + sun * lr * 2.5, lc, if sun.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y });
        let lproj = ortho_proj(-lr, lr, -lr, lr, 0.01, lr * 6.0);
        let light_vp = lproj * lview;
        let shadow_size = 2048u32;
        // camera
        let view = look_at(cam.eye, cam.target, cam.up);
        let aspect = w as f32 / h as f32;
        let proj = match cam.ortho {
            Some((hw, hh)) => ortho_proj(-hw, hw, -hh, hh, cam.near, cam.far),
            None => persp_proj(cam.fov_y, aspect, cam.near, cam.far),
        };
        let fwd = (cam.target - cam.eye).normalize();
        let bg = [srgb_to_lin(BG_SRGB[0]), srgb_to_lin(BG_SRGB[1]), srgb_to_lin(BG_SRGB[2])];
        let uni = Uniforms {
            view_proj: (proj * view).to_cols_array_2d(),
            light_vp: light_vp.to_cols_array_2d(),
            cam_pos: [cam.eye.x, cam.eye.y, cam.eye.z, if cam.ortho.is_some() { 1.0 } else { 0.0 }],
            cam_fwd: [fwd.x, fwd.y, fwd.z, 0.0],
            key_dir: [key.x, key.y, key.z, lt.power],
            p0: [o.mode as f32, if o.wire { 1.0 } else { 0.0 }, sc.grid_minor, sc.grid_minor * 10.0],
            p1: [o.exposure, sc.ground_y, 2.0 * lr / shadow_size as f32, r * 4.0],
            p2: [c.x, sc.ground_y, c.z, if o.grid { 1.0 } else { 0.0 }],
            // the ground blends into the background after tonemapping, i.e. in linear output space
            bg: [bg[0], bg[1], bg[2], match o.transparent { Some(sh) => -sh.clamp(0.0, 1.0), None => 1.0 }],
            p3: [lt.color.x, lt.color.y, lt.color.z, lt.env],
        };
        let ubo = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("uniforms"),
            contents: bytemuck::bytes_of(&uni),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let tex = |label: &str, fmt: wgpu::TextureFormat, w: u32, h: u32, samples: u32, usage: wgpu::TextureUsages| {
            dev.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format: fmt,
                usage,
                view_formats: &[],
            })
        };
        let shadow = tex(
            "shadow",
            DEPTH_FMT,
            shadow_size,
            shadow_size,
            1,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let shadow_view = shadow.create_view(&Default::default());
        let msaa = tex("msaa", COLOR_FMT, w, h, MSAA, wgpu::TextureUsages::RENDER_ATTACHMENT);
        let resolve = tex(
            "resolve",
            COLOR_FMT,
            w,
            h,
            1,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        let depth = tex("depth", DEPTH_FMT, w, h, MSAA, wgpu::TextureUsages::RENDER_ATTACHMENT);
        let (msaa_v, resolve_v, depth_v) = (
            msaa.create_view(&Default::default()),
            resolve.create_view(&Default::default()),
            depth.create_view(&Default::default()),
        );
        let bg_shadow = dev.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bg shadow"),
            layout: &self.bgl_shadow,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: ubo.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&sc.tex_view) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&self.tex_sampler) },
            ],
        });
        let bg_main = dev.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bg main"),
            layout: &self.bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: ubo.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&shadow_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&sc.tex_view) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&self.tex_sampler) },
            ],
        });
        let mut enc = dev.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow pass"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &shadow_view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if sc.n_obj > 0 {
                pass.set_pipeline(&self.pipe_shadow);
                pass.set_bind_group(0, &bg_shadow, &[]);
                pass.set_vertex_buffer(0, sc.vbuf.slice(..));
                pass.draw(0..sc.n_obj, 0..1);
            }
        }
        {
            let clear = match o.transparent {
                Some(_) => wgpu::Color { r: 0.0, g: 0.0, b: 0.0, a: 0.0 },
                None => wgpu::Color { r: bg[0] as f64, g: bg[1] as f64, b: bg[2] as f64, a: 1.0 },
            };
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &msaa_v,
                    depth_slice: None,
                    resolve_target: Some(&resolve_v),
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(clear), store: wgpu::StoreOp::Discard },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_v,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipe);
            pass.set_bind_group(0, &bg_main, &[]);
            pass.set_vertex_buffer(0, sc.vbuf.slice(..));
            pass.draw(0..sc.n_total, 0..1);
        }
        let row = (w * 4).div_ceil(256) * 256;
        let readback = dev.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: (row * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &resolve,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) },
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.queue.submit([enc.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        readback.map_async(wgpu::MapMode::Read, .., move |r| {
            let _ = tx.send(r);
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| anyhow!("GPU poll failed: {e:?}"))?;
        rx.recv()?.map_err(|e| anyhow!("map failed: {e:?}"))?;
        let data = readback.get_mapped_range(..).map_err(|e| anyhow!("mapped range: {e:?}"))?;
        let bytes: &[u8] = &data;
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        for y in 0..h as usize {
            let (row, w4) = (row as usize, w as usize * 4);
            pixels[y * w4..(y + 1) * w4].copy_from_slice(&bytes[y * row..y * row + w4]);
        }
        drop(data);
        if o.transparent.is_some() {
            unpremultiply(&mut pixels);
        }
        let img = RgbaImage::from_raw(w, h, pixels).ok_or_else(|| anyhow!("bad image size"))?;
        readback.unmap();
        Ok(img)
    }
}

// ---------------------------------------------------------------- cameras

pub fn corners(bmin: Vec3, bmax: Vec3) -> [Vec3; 8] {
    let mut out = [Vec3::ZERO; 8];
    for (i, c) in out.iter_mut().enumerate() {
        *c = Vec3::new(
            if i & 1 == 0 { bmin.x } else { bmax.x },
            if i & 2 == 0 { bmin.y } else { bmax.y },
            if i & 4 == 0 { bmin.z } else { bmax.z },
        );
    }
    out
}

/// Orthographic camera looking along -dir (camera placed on the +dir side).
pub fn ortho_cam(bmin: Vec3, bmax: Vec3, dir: Vec3, up: Vec3, aspect: f32) -> Camera {
    let c = (bmin + bmax) * 0.5;
    let r = ((bmax - bmin).length() * 0.5).max(0.01);
    let eye = c + dir.normalize() * r * 3.0;
    let view = look_at(eye, c, up);
    let (mut hw, mut hh) = (0.0f32, 0.0f32);
    for p in corners(bmin, bmax) {
        let q = view.transform_point3(p);
        hw = hw.max(q.x.abs());
        hh = hh.max(q.y.abs());
    }
    let (mut hw, mut hh) = ((hw * 1.12).max(0.01), (hh * 1.12).max(0.01));
    if hw / hh < aspect {
        hw = hh * aspect;
    } else {
        hh = hw / aspect;
    }
    Camera { eye, target: c, up, ortho: Some((hw, hh)), fov_y: 0.0, near: 0.001, far: r * 8.0 }
}

/// Perspective orbit camera; yaw 0 = front (+Z), positive yaw towards +X; pitch up from the horizon.
pub fn orbit_cam(bmin: Vec3, bmax: Vec3, yaw_deg: f32, pitch_deg: f32, aspect: f32, zoom: f32) -> Camera {
    let c = (bmin + bmax) * 0.5;
    let r = ((bmax - bmin).length() * 0.5).max(0.01);
    let fov_y = 30f32.to_radians();
    let (yaw, pitch) = (yaw_deg.to_radians(), pitch_deg.to_radians());
    let dir = Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos());
    let half = if aspect < 1.0 { ((fov_y * 0.5).tan() * aspect).atan() } else { fov_y * 0.5 };
    let dist = r / half.sin() * 1.02 / zoom.max(0.05);
    let up = if pitch_deg.abs() > 89.0 { Vec3::NEG_Z } else { Vec3::Y };
    Camera { eye: c + dir * dist, target: c, up, ortho: None, fov_y, near: dist * 0.02, far: dist + r * 8.0 }
}

/// Orthographic camera for sprites: looks at `target` from yaw/pitch with a square window of
/// half size `half` metres.
/// Direction towards the key light (world space, not normalised); shadows fall away from it.
pub const KEY_LIGHT: Vec3 = Vec3::new(0.55, 1.0, 0.75);
/// Shadow direction for transparent (sprite) renders: from the same side as the key light, but steeper.
pub const SPRITE_SHADOW_LIGHT: Vec3 = Vec3::new(0.22, 1.0, 0.3);

pub fn sprite_cam(target: Vec3, yaw_deg: f32, pitch_deg: f32, half: f32, reach: f32) -> Camera {
    let (yaw, pitch) = (yaw_deg.to_radians(), pitch_deg.to_radians());
    let dir = Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos());
    let up = if pitch_deg.abs() > 89.0 { Vec3::new(-yaw.sin(), 0.0, -yaw.cos()) * pitch_deg.signum() } else { Vec3::Y };
    Camera { eye: target + dir * reach * 3.0, target, up, ortho: Some((half, half)), fov_y: 0.0, near: 0.001, far: reach * 6.0 }
}

/// Pixel position of a world point in a w x h image (None behind the camera).
pub fn project(cam: &Camera, p: Vec3, w: u32, h: u32) -> Option<glam::Vec2> {
    let view = look_at(cam.eye, cam.target, cam.up);
    let proj = match cam.ortho {
        Some((hw, hh)) => ortho_proj(-hw, hw, -hh, hh, cam.near, cam.far),
        None => persp_proj(cam.fov_y, w as f32 / h as f32, cam.near, cam.far),
    };
    let c = proj * view * p.extend(1.0);
    if c.w <= 1e-6 {
        return None;
    }
    Some(glam::Vec2::new((c.x / c.w + 1.0) * 0.5 * w as f32, (1.0 - c.y / c.w) * 0.5 * h as f32))
}

/// A point in the camera's view space (x right, y up, metres from the view axis).
pub fn view_xy(cam: &Camera, p: Vec3) -> glam::Vec2 {
    let q = look_at(cam.eye, cam.target, cam.up).transform_point3(p);
    glam::Vec2::new(q.x, q.y)
}

pub struct NamedView {
    pub label: &'static str,
    pub cam: Camera,
}

pub fn named_view(name: &str, bmin: Vec3, bmax: Vec3, aspect: f32) -> Result<NamedView> {
    Ok(match name {
        "front" => NamedView { label: "FRONT +Z", cam: ortho_cam(bmin, bmax, Vec3::Z, Vec3::Y, aspect) },
        "back" => NamedView { label: "BACK -Z", cam: ortho_cam(bmin, bmax, Vec3::NEG_Z, Vec3::Y, aspect) },
        "side" => NamedView { label: "SIDE +X", cam: ortho_cam(bmin, bmax, Vec3::X, Vec3::Y, aspect) },
        "otherside" => NamedView { label: "SIDE -X", cam: ortho_cam(bmin, bmax, Vec3::NEG_X, Vec3::Y, aspect) },
        "top" => NamedView { label: "TOP +Y", cam: ortho_cam(bmin, bmax, Vec3::Y, Vec3::NEG_Z, aspect) },
        "bottom" => NamedView { label: "BOTTOM -Y", cam: ortho_cam(bmin, bmax, Vec3::NEG_Y, Vec3::Z, aspect) },
        "iso" => NamedView { label: "3/4", cam: orbit_cam(bmin, bmax, 35.0, 22.0, aspect, 1.0) },
        "isoback" => NamedView { label: "3/4 BACK", cam: orbit_cam(bmin, bmax, 215.0, 22.0, aspect, 1.0) },
        other => {
            return Err(anyhow!(
                "unknown view '{other}' (front, back, side, otherside, top, bottom, iso, isoback)"
            ))
        }
    })
}
