//! Bloom: soft-knee bright pass, 13-tap downsample chain, tent upsample (CoD: Advanced Warfare,
//! Jimenez 2014). Composited in the final tone-mapping pass.

use bytemuck::{Pod, Zeroable};
use lightitup_protocol::Bloom3dSpec;
use wgpu::util::DeviceExt;

const LEVELS: usize = 5;
pub(crate) const BLOOM_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

const BLOOM_WGSL: &str = r#"
@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
struct BloomU { threshold: f32, knee: f32, texel: vec2<f32> };
@group(0) @binding(2) var<uniform> bu: BloomU;

struct VsOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    var p = array<vec2<f32>, 3>(vec2<f32>(-1.0, -3.0), vec2<f32>(3.0, 1.0), vec2<f32>(-1.0, 1.0));
    var out: VsOut;
    out.pos = vec4<f32>(p[vid], 0.0, 1.0);
    out.uv = vec2<f32>(p[vid].x * 0.5 + 0.5, 0.5 - p[vid].y * 0.5);
    return out;
}

fn tap(uv: vec2<f32>, o: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(src, samp, uv + o * bu.texel, 0.0).rgb;
}

fn down13(uv: vec2<f32>) -> vec3<f32> {
    let a = tap(uv, vec2<f32>(-2.0, 2.0));
    let b = tap(uv, vec2<f32>(0.0, 2.0));
    let c = tap(uv, vec2<f32>(2.0, 2.0));
    let d = tap(uv, vec2<f32>(-2.0, 0.0));
    let e = tap(uv, vec2<f32>(0.0, 0.0));
    let f = tap(uv, vec2<f32>(2.0, 0.0));
    let g = tap(uv, vec2<f32>(-2.0, -2.0));
    let h = tap(uv, vec2<f32>(0.0, -2.0));
    let i = tap(uv, vec2<f32>(2.0, -2.0));
    let j = tap(uv, vec2<f32>(-1.0, 1.0));
    let k = tap(uv, vec2<f32>(1.0, 1.0));
    let l = tap(uv, vec2<f32>(-1.0, -1.0));
    let m = tap(uv, vec2<f32>(1.0, -1.0));
    return e * 0.125 + (a + c + g + i) * 0.03125 + (b + d + f + h) * 0.0625 + (j + k + l + m) * 0.125;
}

@fragment
fn fs_prefilter(in: VsOut) -> @location(0) vec4<f32> {
    let c = down13(in.uv);
    let br = max(c.r, max(c.g, c.b));
    var rq = clamp(br - bu.threshold + bu.knee, 0.0, 2.0 * bu.knee);
    rq = rq * rq / (4.0 * bu.knee + 1e-4);
    let contrib = max(rq, br - bu.threshold) / max(br, 1e-4);
    return vec4<f32>(c * contrib, 1.0);
}

@fragment
fn fs_down(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(down13(in.uv), 1.0);
}

@fragment
fn fs_up(in: VsOut) -> @location(0) vec4<f32> {
    var s = tap(in.uv, vec2<f32>(0.0, 0.0)) * 4.0;
    s = s + (tap(in.uv, vec2<f32>(-1.0, 0.0)) + tap(in.uv, vec2<f32>(1.0, 0.0)) + tap(in.uv, vec2<f32>(0.0, -1.0)) + tap(in.uv, vec2<f32>(0.0, 1.0))) * 2.0;
    s = s + tap(in.uv, vec2<f32>(-1.0, -1.0)) + tap(in.uv, vec2<f32>(1.0, -1.0)) + tap(in.uv, vec2<f32>(-1.0, 1.0)) + tap(in.uv, vec2<f32>(1.0, 1.0));
    return vec4<f32>(s / 16.0, 1.0);
}
"#;

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct BloomU {
    threshold: f32,
    knee: f32,
    texel: [f32; 2],
}

struct Level {
    view: wgpu::TextureView,
    w: u32,
    h: u32,
}

pub(crate) struct Bloom {
    bgl: wgpu::BindGroupLayout,
    /// prefilter, down, up — compiled on first bloom use.
    pipes: Option<[wgpu::RenderPipeline; 3]>,
    sampler: wgpu::Sampler,
    chain: Option<(u32, u32, Vec<Level>)>,
    pub black: wgpu::TextureView,
    pub sampler_for_composite: wgpu::Sampler,
}

impl Bloom {
    pub fn new(device: &wgpu::Device) -> Self {
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bloom_bgl"),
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
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
            ],
        });
        let sampler = || {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("bloom_sampler"),
                address_mode_u: wgpu::AddressMode::ClampToEdge,
                address_mode_v: wgpu::AddressMode::ClampToEdge,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            })
        };
        let black = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("bloom_black"),
                size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: BLOOM_FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            pipes: None,
            bgl,
            sampler: sampler(),
            chain: None,
            black,
            sampler_for_composite: sampler(),
        }
    }

    fn ensure_pipes(&mut self, device: &wgpu::Device) -> [wgpu::RenderPipeline; 3] {
        if let Some(p) = &self.pipes {
            return p.clone();
        }
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("bloom_pl"),
            bind_group_layouts: &[Some(&self.bgl)],
            immediate_size: 0,
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("bloom"), source: wgpu::ShaderSource::Wgsl(BLOOM_WGSL.into()) });
        let pipe = |entry: &str, blend: Option<wgpu::BlendState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    buffers: &[],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    targets: &[Some(wgpu::ColorTargetState { format: BLOOM_FORMAT, blend, write_mask: wgpu::ColorWrites::ALL })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        // Upsample blends into the finer level: dst = up·radius + dst·(1 − radius).
        let lerp = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Constant,
            dst_factor: wgpu::BlendFactor::OneMinusConstant,
            operation: wgpu::BlendOperation::Add,
        };
        let pipes = [pipe("fs_prefilter", None), pipe("fs_down", None), pipe("fs_up", Some(wgpu::BlendState { color: lerp, alpha: lerp }))];
        self.pipes = Some(pipes.clone());
        pipes
    }

    fn ensure_chain(&mut self, device: &wgpu::Device, w: u32, h: u32) {
        if self.chain.as_ref().is_some_and(|(cw, ch, _)| *cw == w && *ch == h) {
            return;
        }
        let mut levels = Vec::with_capacity(LEVELS);
        let (mut lw, mut lh) = ((w / 2).max(1), (h / 2).max(1));
        for i in 0..LEVELS {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("bloom_level"),
                size: wgpu::Extent3d { width: lw, height: lh, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: BLOOM_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            levels.push(Level { view: tex.create_view(&wgpu::TextureViewDescriptor::default()), w: lw, h: lh });
            if i + 1 < LEVELS {
                lw = (lw / 2).max(1);
                lh = (lh / 2).max(1);
            }
        }
        self.chain = Some((w, h, levels));
    }

    /// Half-res bloom result of the last [`Bloom::run`].
    pub fn output(&self) -> &wgpu::TextureView {
        self.chain.as_ref().map(|c| &c.2[0].view).unwrap_or(&self.black)
    }

    /// Runs the bloom chain over the resolved HDR image.
    pub fn run(&mut self, device: &wgpu::Device, enc: &mut wgpu::CommandEncoder, hdr: &wgpu::TextureView, w: u32, h: u32, spec: &Bloom3dSpec) {
        let [prefilter, down, up] = self.ensure_pipes(device);
        self.ensure_chain(device, w, h);
        let threshold = spec.threshold.max(0.0);
        let levels = &self.chain.as_ref().expect("chain").2;
        let bind = |src: &wgpu::TextureView, src_w: u32, src_h: u32| {
            let u = BloomU { threshold, knee: threshold * 0.5, texel: [1.0 / src_w as f32, 1.0 / src_h as f32] };
            let buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("bloom_u"),
                contents: bytemuck::bytes_of(&u),
                usage: wgpu::BufferUsages::UNIFORM,
            });
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("bloom_bg"),
                layout: &self.bgl,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(src) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                    wgpu::BindGroupEntry { binding: 2, resource: buf.as_entire_binding() },
                ],
            })
        };
        let pass = |enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, p: &wgpu::RenderPipeline, bg: &wgpu::BindGroup, load: wgpu::LoadOp<wgpu::Color>, k: f64| {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("bloom_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            rp.set_pipeline(p);
            rp.set_bind_group(0, bg, &[]);
            rp.set_blend_constant(wgpu::Color { r: k, g: k, b: k, a: k });
            rp.draw(0..3, 0..1);
        };
        let clear = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
        pass(enc, &levels[0].view, &prefilter, &bind(hdr, w, h), clear, 0.0);
        for i in 1..LEVELS {
            pass(enc, &levels[i].view, &down, &bind(&levels[i - 1].view, levels[i - 1].w, levels[i - 1].h), clear, 0.0);
        }
        let radius = spec.radius.clamp(0.0, 1.0) as f64;
        for i in (0..LEVELS - 1).rev() {
            pass(enc, &levels[i].view, &up, &bind(&levels[i + 1].view, levels[i + 1].w, levels[i + 1].h), wgpu::LoadOp::Load, radius);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{gpu, px};
    use lightitup_protocol::{Bloom3dSpec, Camera3dSpec, Fog3dSpec, Mesh3dSpec, Scene3dSpec, ToneMapping};

    fn glow_scene(emissive_intensity: f32, bloom: Option<Bloom3dSpec>) -> Scene3dSpec {
        Scene3dSpec {
            camera: Camera3dSpec { position: [0.0, 0.0, 3.0], fov_deg: 40.0, ..Default::default() },
            meshes: vec![Mesh3dSpec {
                primitive: "sphere".into(),
                radius: Some(0.3),
                color: "#000000".into(),
                emissive: Some("#ffffff".into()),
                emissive_intensity,
                ..Default::default()
            }],
            bloom,
            ..Default::default()
        }
    }

    #[test]
    fn bloom_spreads_light_beyond_emissive_edge() {
        let Some(mut r) = gpu() else { return };
        // Silhouette radius ≈ 8.8 px around the center (32, 32); x = 47 is ~6 px outside it.
        let plain = r.render_scene(&glow_scene(6.0, None), 64, 64).unwrap();
        assert_eq!(px(&plain.bgra, 64, 47, 32)[3], 0);
        let glow = r.render_scene(&glow_scene(6.0, Some(Bloom3dSpec::default())), 64, 64).unwrap();
        assert!(super::super::tests::noisy(&glow.diagnostics).is_empty(), "{:?}", glow.diagnostics);
        let halo = px(&glow.bgra, 64, 47, 32);
        assert!(halo[3] > 0 && halo[2] > 0, "glow should reach past the silhouette over transparency: {halo:?}");
        assert!(glow.bgra.chunks_exact(4).all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]), "stays premultiplied");
    }

    #[test]
    fn bloom_threshold_excludes_dim_pixels() {
        let Some(mut r) = gpu() else { return };
        let a = r.render_scene(&glow_scene(0.5, None), 64, 64).unwrap();
        let b = r.render_scene(&glow_scene(0.5, Some(Bloom3dSpec { threshold: 1.0, ..Default::default() })), 64, 64).unwrap();
        let worst = a.bgra.iter().zip(&b.bgra).map(|(x, y)| (*x as i32 - *y as i32).abs()).max().unwrap();
        assert!(worst <= 1, "below-threshold pixels must not bloom (diff {worst})");
    }

    fn fog_scene(fog: Option<Fog3dSpec>) -> Scene3dSpec {
        Scene3dSpec {
            camera: Camera3dSpec { position: [0.0, 0.0, 5.0], fov_deg: 40.0, ..Default::default() },
            ambient_intensity: std::f32::consts::PI,
            meshes: vec![Mesh3dSpec { primitive: "box".into(), position: [0.0, 0.0, -20.0], scale: [8.0; 3], ..Default::default() }],
            fog,
            tone_mapping: ToneMapping::None,
            ..Default::default()
        }
    }

    #[test]
    fn linear_fog_fades_far_mesh_to_fog_color() {
        let Some(mut r) = gpu() else { return };
        let fog = Fog3dSpec { color: "#ff0000".into(), near: Some(1.0), far: Some(10.0), density: None };
        let out = r.render_scene(&fog_scene(Some(fog)), 32, 32).unwrap();
        let c = px(&out.bgra, 32, 16, 16);
        assert!(c[2] > 250 && c[1] < 5 && c[0] < 5, "fully fogged mesh shows the fog color: {c:?}");
    }

    #[test]
    fn exp2_fog_density_zero_is_noop() {
        let Some(mut r) = gpu() else { return };
        let a = r.render_scene(&fog_scene(None), 32, 32).unwrap();
        let fog = Fog3dSpec { color: "#ff0000".into(), density: Some(0.0), ..Default::default() };
        let b = r.render_scene(&fog_scene(Some(fog)), 32, 32).unwrap();
        assert_eq!(a.bgra, b.bgra);
    }

    #[test]
    fn fog_without_parameters_warns() {
        let Some(mut r) = gpu() else { return };
        let out = r.render_scene(&fog_scene(Some(Fog3dSpec::default())), 16, 16).unwrap();
        assert!(out.diagnostics.iter().any(|d| d.code == "invalid_value" && d.source.as_deref() == Some("fog")));
    }
}
