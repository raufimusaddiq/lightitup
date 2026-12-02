//! Image-based lighting: environment cubemaps from equirect images (PNG/JPG/.hdr) or an agent
//! WGSL `fn sky(dir: vec3f) -> vec3f`, GGX-prefiltered specular, irradiance, and a BRDF LUT.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use lightitup_protocol::{Diagnostic, Environment3dSpec};
use wgpu::util::DeviceExt;

use super::hooks::{LIB_WGSL, validate_wgsl_contract};
use super::textures::{MAX_TEXTURE_DIM, decode_ldr_bytes, read_bytes};

const IBL_COMMON: &str = include_str!("shaders/ibl.wgsl");
pub(crate) const ENV_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const BASE_SIZE: u32 = 512;
const BASE_MIPS: u32 = 10;
const SPEC_SIZE: u32 = 256;
pub(crate) const SPEC_MIPS: u32 = 6;
const IRR_SIZE: u32 = 32;
const LUT_SIZE: u32 = 128;
const ENV_CACHE_CAP: usize = 4;
const SKY_CONTRACT: &str = "fn sky(dir: vec3f) -> vec3f";

const MAP_FS: &str = r#"
@group(0) @binding(1) var equirect: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
@fragment
fn fs_main(in: IblVsOut) -> @location(0) vec4<f32> {
    let d = env_rotate(face_dir(iu.face, in.uv));
    let uv = vec2<f32>(atan2(d.z, d.x) / (2.0 * IBL_PI) + 0.5, 0.5 - asin(clamp(d.y, -1.0, 1.0)) / IBL_PI);
    return vec4<f32>(textureSampleLevel(equirect, samp, uv, 0.0).rgb, 1.0);
}
"#;

const SKY_FS: &str = r#"
@fragment
fn fs_main(in: IblVsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(max(sky(env_rotate(face_dir(iu.face, in.uv))), vec3<f32>(0.0)), 1.0);
}
"#;

const CUBE_SRC: &str = r#"
@group(0) @binding(1) var src: texture_cube<f32>;
@group(0) @binding(2) var samp: sampler;
"#;

const MIP_FS: &str = r#"
@fragment
fn fs_main(in: IblVsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(textureSampleLevel(src, samp, face_dir(iu.face, in.uv), 0.0).rgb, 1.0);
}
"#;

const PREFILTER_FS: &str = r#"
@fragment
fn fs_main(in: IblVsOut) -> @location(0) vec4<f32> {
    let n = face_dir(iu.face, in.uv);
    if (iu.roughness <= 0.0) {
        return vec4<f32>(textureSampleLevel(src, samp, n, 0.0).rgb, 1.0);
    }
    let alpha = iu.roughness * iu.roughness;
    let texel_sa = 4.0 * IBL_PI / (6.0 * iu.src_res * iu.src_res);
    var sum = vec3<f32>(0.0);
    var weight = 0.0;
    let count = 64u;
    for (var i = 0u; i < count; i = i + 1u) {
        let h = importance_sample_ggx(hammersley(i, count), n, alpha);
        let l = normalize(2.0 * dot(n, h) * h - n);
        let n_o_l = dot(n, l);
        if (n_o_l > 0.0) {
            let pdf = ibl_d_ggx(alpha, saturate(dot(n, h))) * 0.25 + 1e-4;
            let sample_sa = 1.0 / (f32(count) * pdf);
            let lod = max(0.5 * log2(sample_sa / texel_sa), 0.0);
            sum = sum + textureSampleLevel(src, samp, l, lod).rgb * n_o_l;
            weight = weight + n_o_l;
        }
    }
    return vec4<f32>(sum / max(weight, 1e-4), 1.0);
}
"#;

const IRRADIANCE_FS: &str = r#"
@fragment
fn fs_main(in: IblVsOut) -> @location(0) vec4<f32> {
    let n = face_dir(iu.face, in.uv);
    let up = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), abs(n.y) < 0.999);
    let tx = normalize(cross(up, n));
    let ty = cross(n, tx);
    var sum = vec3<f32>(0.0);
    var count = 0.0;
    for (var p = 0u; p < 48u; p = p + 1u) {
        let phi = (f32(p) + 0.5) / 48.0 * 2.0 * IBL_PI;
        for (var t = 0u; t < 16u; t = t + 1u) {
            let theta = (f32(t) + 0.5) / 16.0 * 0.5 * IBL_PI;
            let ts = vec3<f32>(sin(theta) * cos(phi), sin(theta) * sin(phi), cos(theta));
            let dir = tx * ts.x + ty * ts.y + n * ts.z;
            sum = sum + textureSampleLevel(src, samp, dir, iu.lod).rgb * cos(theta) * sin(theta);
            count = count + 1.0;
        }
    }
    // E/π: a constant environment L yields exactly L, so diffuse = albedo × this.
    return vec4<f32>(IBL_PI * sum / count, 1.0);
}
"#;

const LUT_FS: &str = r#"
@fragment
fn fs_main(in: IblVsOut) -> @location(0) vec4<f32> {
    let n_o_v = max(in.uv.x, 1e-3);
    let roughness = in.uv.y;
    let alpha = roughness * roughness;
    let v = vec3<f32>(sqrt(1.0 - n_o_v * n_o_v), 0.0, n_o_v);
    let n = vec3<f32>(0.0, 0.0, 1.0);
    let k = alpha / 2.0;
    var a = 0.0;
    var b = 0.0;
    let count = 256u;
    for (var i = 0u; i < count; i = i + 1u) {
        let h = importance_sample_ggx(hammersley(i, count), n, max(alpha, 1e-4));
        let l = normalize(2.0 * dot(v, h) * h - v);
        let n_o_l = saturate(l.z);
        let n_o_h = saturate(h.z);
        let v_o_h = saturate(dot(v, h));
        if (n_o_l > 0.0) {
            let g = (n_o_l / (n_o_l * (1.0 - k) + k)) * (n_o_v / (n_o_v * (1.0 - k) + k));
            let g_vis = g * v_o_h / (n_o_h * n_o_v);
            let fc = pow(1.0 - v_o_h, 5.0);
            a = a + (1.0 - fc) * g_vis;
            b = b + fc * g_vis;
        }
    }
    return vec4<f32>(a / f32(count), b / f32(count), 0.0, 1.0);
}
"#;

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable, Default)]
struct IblU {
    face: u32,
    mode: u32,
    roughness: f32,
    lod: f32,
    rot_cos: f32,
    rot_sin: f32,
    src_res: f32,
    _pad: f32,
}

pub(crate) struct EnvMaps {
    pub base: wgpu::TextureView,
    pub specular: wgpu::TextureView,
    pub irradiance: wgpu::TextureView,
}

/// Radiance RGBE (`.hdr`) → linear RGB floats. Supports new-style RLE and flat scanlines.
pub(crate) fn decode_hdr(bytes: &[u8]) -> Result<(u32, u32, Vec<[f32; 3]>), String> {
    if !(bytes.starts_with(b"#?RADIANCE") || bytes.starts_with(b"#?RGBE")) {
        return Err("not a Radiance .hdr file (missing #?RADIANCE header)".into());
    }
    let mut pos = 0usize;
    let line = |pos: &mut usize| -> Result<String, String> {
        let start = *pos;
        while *pos < bytes.len() && bytes[*pos] != b'\n' {
            *pos += 1;
        }
        if *pos >= bytes.len() {
            return Err("truncated header".into());
        }
        *pos += 1;
        Ok(String::from_utf8_lossy(&bytes[start..*pos - 1]).trim().to_string())
    };
    loop {
        let l = line(&mut pos)?;
        if l.is_empty() {
            break;
        }
        if let Some(fmt) = l.strip_prefix("FORMAT=")
            && fmt != "32-bit_rle_rgbe"
        {
            return Err(format!("unsupported .hdr format {fmt}"));
        }
    }
    let res = line(&mut pos)?;
    let parts: Vec<&str> = res.split_whitespace().collect();
    let (h, w) = match parts.as_slice() {
        ["-Y", h, "+X", w] => (h.parse::<u32>().map_err(|e| e.to_string())?, w.parse::<u32>().map_err(|e| e.to_string())?),
        _ => return Err(format!("unsupported .hdr orientation `{res}` (expected -Y H +X W)")),
    };
    if w == 0 || h == 0 {
        return Err("image has zero size".into());
    }
    if w > MAX_TEXTURE_DIM * 2 || h > MAX_TEXTURE_DIM {
        return Err(format!("too large: {w}×{h}"));
    }
    let (wu, hu) = (w as usize, h as usize);
    let mut out = Vec::with_capacity(wu * hu);
    let mut scan = vec![[0u8; 4]; wu];
    let trunc = || "truncated pixel data".to_string();
    for _ in 0..hu {
        let rle = (8..0x8000).contains(&wu)
            && bytes.len() >= pos + 4
            && bytes[pos] == 2
            && bytes[pos + 1] == 2
            && ((bytes[pos + 2] as usize) << 8 | bytes[pos + 3] as usize) == wu;
        if rle {
            pos += 4;
            for ch in 0..4 {
                let mut x = 0usize;
                while x < wu {
                    let c = *bytes.get(pos).ok_or_else(trunc)? as usize;
                    pos += 1;
                    if c > 128 {
                        let n = c - 128;
                        let v = *bytes.get(pos).ok_or_else(trunc)?;
                        pos += 1;
                        if x + n > wu {
                            return Err("corrupt RLE run".into());
                        }
                        for px in &mut scan[x..x + n] {
                            px[ch] = v;
                        }
                        x += n;
                    } else {
                        if c == 0 || x + c > wu {
                            return Err("corrupt RLE run".into());
                        }
                        let src = bytes.get(pos..pos + c).ok_or_else(trunc)?;
                        for (px, &v) in scan[x..x + c].iter_mut().zip(src) {
                            px[ch] = v;
                        }
                        pos += c;
                        x += c;
                    }
                }
            }
        } else {
            let src = bytes.get(pos..pos + wu * 4).ok_or_else(trunc)?;
            for (px, q) in scan.iter_mut().zip(src.chunks_exact(4)) {
                px.copy_from_slice(q);
            }
            pos += wu * 4;
        }
        out.extend(scan.iter().map(|p| {
            if p[3] == 0 {
                [0.0; 3]
            } else {
                let f = 2f32.powi(p[3] as i32 - 136);
                [(p[0] as f32 + 0.5) * f, (p[1] as f32 + 0.5) * f, (p[2] as f32 + 0.5) * f]
            }
        }));
    }
    Ok((w, h, out))
}

fn srgb_to_lin(b: u8) -> f32 {
    let c = b as f32 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn cube_tex(device: &wgpu::Device, label: &str, size: u32, mips: u32, format: wgpu::TextureFormat) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 6 },
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    })
}

fn cube_view(t: &wgpu::Texture, base_mip: u32, mips: Option<u32>) -> wgpu::TextureView {
    t.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::Cube),
        base_mip_level: base_mip,
        mip_level_count: mips,
        ..Default::default()
    })
}

fn face_view(t: &wgpu::Texture, face: u32, mip: u32) -> wgpu::TextureView {
    t.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2),
        base_mip_level: mip,
        mip_level_count: Some(1),
        base_array_layer: face,
        array_layer_count: Some(1),
        ..Default::default()
    })
}

pub(crate) struct Ibl {
    map_bgl: wgpu::BindGroupLayout,
    cube_bgl: wgpu::BindGroupLayout,
    u_bgl: wgpu::BindGroupLayout,
    /// map, mip, prefilter, irradiance — compiled on first environment use (FXC is slow).
    pipes: Option<[wgpu::RenderPipeline; 4]>,
    sampler: wgpu::Sampler,
    sky_pipelines: HashMap<u64, wgpu::RenderPipeline>,
    sky_errors: HashMap<u64, Diagnostic>,
    cache: HashMap<u64, (Arc<EnvMaps>, u64)>,
    clock: u64,
    lut: Option<wgpu::TextureView>,
    dummy_lut: wgpu::TextureView,
    pub dummy: Arc<EnvMaps>,
}

fn pipeline(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

impl Ibl {
    pub fn new(device: &wgpu::Device) -> Self {
        let u_entry = wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let tex_entry = |dim| wgpu::BindGroupLayoutEntry {
            binding: 1,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: dim, multisampled: false },
            count: None,
        };
        let samp_entry = wgpu::BindGroupLayoutEntry {
            binding: 2,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        };
        let bgl = |label: &str, e: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries: e })
        };
        let map_bgl = bgl("ibl_map_bgl", &[u_entry, tex_entry(wgpu::TextureViewDimension::D2), samp_entry]);
        let cube_bgl = bgl("ibl_cube_bgl", &[u_entry, tex_entry(wgpu::TextureViewDimension::Cube), samp_entry]);
        let u_bgl = bgl("ibl_u_bgl", &[u_entry]);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ibl_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });

        let dummy_lut = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("brdf_lut_dummy"),
                size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rg16Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor::default());
        let dummy_cube = |label| {
            let t = cube_tex(device, label, 1, 1, ENV_FORMAT);
            cube_view(&t, 0, None)
        };
        let dummy = Arc::new(EnvMaps { base: dummy_cube("env_dummy_base"), specular: dummy_cube("env_dummy_spec"), irradiance: dummy_cube("env_dummy_irr") });
        Self {
            map_bgl,
            cube_bgl,
            u_bgl,
            pipes: None,
            sampler,
            sky_pipelines: HashMap::new(),
            sky_errors: HashMap::new(),
            cache: HashMap::new(),
            clock: 0,
            lut: None,
            dummy_lut,
            dummy,
        }
    }

    /// The BRDF LUT once any environment was built; a 1×1 placeholder before that (unused: has_env = 0).
    pub fn lut_view(&self) -> &wgpu::TextureView {
        self.lut.as_ref().unwrap_or(&self.dummy_lut)
    }

    /// Compiles the generation pipelines and renders the BRDF LUT on first use.
    fn ensure_pipes(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> [wgpu::RenderPipeline; 4] {
        if let Some(p) = &self.pipes {
            return p.clone();
        }
        let layout = |b: Option<&wgpu::BindGroupLayout>| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("ibl_pl"),
                bind_group_layouts: &[b],
                immediate_size: 0,
            })
        };
        let module = |label: &str, src: String| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source: wgpu::ShaderSource::Wgsl(src.into()) })
        };
        let map_pl = layout(Some(&self.map_bgl));
        let cube_pl = layout(Some(&self.cube_bgl));
        let pipes = [
            pipeline(device, "ibl_map", &map_pl, &module("ibl_map", format!("{IBL_COMMON}{MAP_FS}")), ENV_FORMAT),
            pipeline(device, "ibl_mip", &cube_pl, &module("ibl_mip", format!("{IBL_COMMON}{CUBE_SRC}{MIP_FS}")), ENV_FORMAT),
            pipeline(device, "ibl_prefilter", &cube_pl, &module("ibl_prefilter", format!("{IBL_COMMON}{CUBE_SRC}{PREFILTER_FS}")), ENV_FORMAT),
            pipeline(device, "ibl_irradiance", &cube_pl, &module("ibl_irr", format!("{IBL_COMMON}{CUBE_SRC}{IRRADIANCE_FS}")), ENV_FORMAT),
        ];
        let lut_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("brdf_lut"),
            size: wgpu::Extent3d { width: LUT_SIZE, height: LUT_SIZE, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg16Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let lut_view = lut_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let lut_pipeline =
            pipeline(device, "brdf_lut", &layout(Some(&self.u_bgl)), &module("brdf_lut", format!("{IBL_COMMON}{LUT_FS}")), wgpu::TextureFormat::Rg16Float);
        let lut_u = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("lut_u"),
            contents: bytemuck::bytes_of(&IblU::default()),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let lut_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lut_bg"),
            layout: &self.u_bgl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: lut_u.as_entire_binding() }],
        });
        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("brdf_lut") });
        draw_fullscreen(&mut enc, &lut_view, &lut_pipeline, &lut_bg);
        queue.submit(std::iter::once(enc.finish()));
        self.lut = Some(lut_view);
        self.pipes = Some(pipes.clone());
        pipes
    }

    /// Environment maps for `env` (cached); `None` + diagnostic when the source can't be used.
    pub fn get(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, env: &Environment3dSpec, diags: &mut Vec<Diagnostic>) -> Option<Arc<EnvMaps>> {
        let sky = env.wgsl.as_deref().map(str::trim).filter(|s| !s.is_empty());
        let map = env.map.as_deref().filter(|m| !m.trim().is_empty());
        let mut h = std::collections::hash_map::DefaultHasher::new();
        env.rotation_deg.to_bits().hash(&mut h);
        match (sky, map) {
            (Some(src), _) => ("sky", src).hash(&mut h),
            (None, Some(m)) => {
                ("map", m).hash(&mut h);
                if let Ok(meta) = std::fs::metadata(m) {
                    meta.len().hash(&mut h);
                    meta.modified().ok().hash(&mut h);
                }
            }
            (None, None) => {
                diags.push(
                    Diagnostic::warning("invalid_value", "environment needs `map` (asset://….hdr/.png/.jpg) or `wgsl` (fn sky)")
                        .with_source("environment"),
                );
                return None;
            }
        }
        let key = h.finish();
        self.clock += 1;
        if let Some((maps, used)) = self.cache.get_mut(&key) {
            *used = self.clock;
            return Some(maps.clone());
        }
        let maps = Arc::new(self.build(device, queue, env, sky, map, diags)?);
        self.cache.insert(key, (maps.clone(), self.clock));
        if self.cache.len() > ENV_CACHE_CAP
            && let Some(old) = self.cache.iter().min_by_key(|(_, (_, u))| *u).map(|(k, _)| *k)
        {
            self.cache.remove(&old);
        }
        Some(maps)
    }

    fn sky_pipeline(&mut self, device: &wgpu::Device, agent: &str, diags: &mut Vec<Diagnostic>) -> Option<wgpu::RenderPipeline> {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        agent.hash(&mut h);
        let key = h.finish();
        if let Some(p) = self.sky_pipelines.get(&key) {
            return Some(p.clone());
        }
        if let Some(d) = self.sky_errors.get(&key) {
            diags.push(d.clone());
            return None;
        }
        let prefix = format!("{IBL_COMMON}{LIB_WGSL}\n");
        let prefix_lines = prefix.matches('\n').count() as u32;
        let src = format!("{prefix}{agent}\n{SKY_FS}");
        if let Err(d) = validate_wgsl_contract(&src, prefix_lines, agent, "environment", SKY_CONTRACT) {
            if self.sky_errors.len() > 32 {
                self.sky_errors.clear();
            }
            self.sky_errors.insert(key, d.clone());
            diags.push(d);
            return None;
        }
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("ibl_sky"), source: wgpu::ShaderSource::Wgsl(src.into()) });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ibl_sky_pl"),
            bind_group_layouts: &[Some(&self.u_bgl)],
            immediate_size: 0,
        });
        let p = pipeline(device, "ibl_sky", &layout, &module, ENV_FORMAT);
        if self.sky_pipelines.len() >= 16 {
            self.sky_pipelines.clear();
        }
        self.sky_pipelines.insert(key, p.clone());
        Some(p)
    }

    fn build(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        env: &Environment3dSpec,
        sky: Option<&str>,
        map: Option<&str>,
        diags: &mut Vec<Diagnostic>,
    ) -> Option<EnvMaps> {
        let [map_pipeline, mip_pipeline, prefilter_pipeline, irradiance_pipeline] = self.ensure_pipes(device, queue);
        let (rs, rc) = env.rotation_deg.to_radians().sin_cos();
        let u_buf = |face: u32, roughness: f32, lod: f32, src_res: f32| {
            let u = IblU { face, mode: 0, roughness, lod, rot_cos: rc, rot_sin: rs, src_res, _pad: 0.0 };
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("ibl_u"),
                contents: bytemuck::bytes_of(&u),
                usage: wgpu::BufferUsages::UNIFORM,
            })
        };
        let base = cube_tex(device, "env_base", BASE_SIZE, BASE_MIPS, ENV_FORMAT);
        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("ibl_build") });

        // 1. Base cube, mip 0, from the sky hook or the equirect map.
        if let Some(agent) = sky {
            let p = self.sky_pipeline(device, agent, diags)?;
            for face in 0..6 {
                let ub = u_buf(face, 0.0, 0.0, 0.0);
                let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("ibl_sky_bg"),
                    layout: &self.u_bgl,
                    entries: &[wgpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() }],
                });
                draw_fullscreen(&mut enc, &face_view(&base, face, 0), &p, &bg);
            }
        } else if let Some(path) = map {
            let eq = match load_equirect(device, queue, path) {
                Ok(v) => v,
                Err(e) => {
                    let code = if e.starts_with("too large") { "texture_too_large" } else { "asset_decode_failed" };
                    diags.push(
                        Diagnostic::error(code, format!("environment map: {e}"))
                            .with_hint("use an equirectangular .hdr, .png or .jpg (2:1) under assets/")
                            .with_source("environment.map"),
                    );
                    return None;
                }
            };
            for face in 0..6 {
                let ub = u_buf(face, 0.0, 0.0, 0.0);
                let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("ibl_map_bg"),
                    layout: &self.map_bgl,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&eq) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                    ],
                });
                draw_fullscreen(&mut enc, &face_view(&base, face, 0), &map_pipeline, &bg);
            }
        }

        let cube_bg = |view: &wgpu::TextureView, ub: &wgpu::Buffer| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ibl_cube_bg"),
                layout: &self.cube_bgl,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(view) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                ],
            })
        };
        // 2. Base mip chain (each mip samples only the previous one).
        for mip in 1..BASE_MIPS {
            let src = cube_view(&base, mip - 1, Some(1));
            for face in 0..6 {
                let ub = u_buf(face, 0.0, 0.0, 0.0);
                draw_fullscreen(&mut enc, &face_view(&base, face, mip), &mip_pipeline, &cube_bg(&src, &ub));
            }
        }
        let base_all = cube_view(&base, 0, None);
        // 3. GGX-prefiltered specular, roughness = mip / (SPEC_MIPS − 1).
        let spec = cube_tex(device, "env_specular", SPEC_SIZE, SPEC_MIPS, ENV_FORMAT);
        for mip in 0..SPEC_MIPS {
            let roughness = mip as f32 / (SPEC_MIPS - 1) as f32;
            for face in 0..6 {
                let ub = u_buf(face, roughness, 0.0, BASE_SIZE as f32);
                draw_fullscreen(&mut enc, &face_view(&spec, face, mip), &prefilter_pipeline, &cube_bg(&base_all, &ub));
            }
        }
        // 4. Irradiance (cosine convolution of a low mip).
        let irr = cube_tex(device, "env_irradiance", IRR_SIZE, 1, ENV_FORMAT);
        for face in 0..6 {
            let ub = u_buf(face, 0.0, 5.0, BASE_SIZE as f32);
            draw_fullscreen(&mut enc, &face_view(&irr, face, 0), &irradiance_pipeline, &cube_bg(&base_all, &ub));
        }
        queue.submit(std::iter::once(enc.finish()));
        Some(EnvMaps { base: base_all, specular: cube_view(&spec, 0, None), irradiance: cube_view(&irr, 0, None) })
    }
}

/// Loads an equirect image as a linear Rgba16Float texture.
fn load_equirect(device: &wgpu::Device, queue: &wgpu::Queue, path: &str) -> Result<wgpu::TextureView, String> {
    let bytes = read_bytes(path)?;
    let (w, h, rgb): (u32, u32, Vec<[f32; 3]>) = if bytes.starts_with(b"#?") {
        decode_hdr(&bytes)?
    } else {
        let (w, h, px) = decode_ldr_bytes(&bytes)?;
        (w, h, px.chunks_exact(4).map(|p| [srgb_to_lin(p[0]), srgb_to_lin(p[1]), srgb_to_lin(p[2])]).collect())
    };
    let data: Vec<u16> = rgb.iter().flat_map(|c| [c[0], c[1], c[2], 1.0]).map(|v| half::f16::from_f32(v.min(65000.0)).to_bits()).collect();
    let tex = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("env_equirect"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: ENV_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        bytemuck::cast_slice(&data),
    );
    Ok(tex.create_view(&wgpu::TextureViewDescriptor::default()))
}

fn draw_fullscreen(enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, p: &wgpu::RenderPipeline, bg: &wgpu::BindGroup) {
    let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("ibl_pass"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(p);
    pass.set_bind_group(0, bg, &[]);
    pass.draw(0..3, 0..1);
}

#[cfg(test)]
mod tests {
    use super::super::tests::{gpu, px};
    use super::*;
    use lightitup_protocol::{Camera3dSpec, Environment3dSpec, Mesh3dSpec, Scene3dSpec};

    fn rgbe(c: [f32; 3]) -> [u8; 4] {
        let m = c[0].max(c[1]).max(c[2]);
        if m < 1e-32 {
            return [0; 4];
        }
        let e = m.log2().floor() as i32 + 1;
        let scale = 256.0 / 2f32.powi(e);
        [(c[0] * scale) as u8, (c[1] * scale) as u8, (c[2] * scale) as u8, (e + 128) as u8]
    }

    fn hdr_file(w: usize, h: usize, px: &[[f32; 3]], rle: bool) -> Vec<u8> {
        let mut out = format!("#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y {h} +X {w}\n").into_bytes();
        for row in px.chunks(w) {
            let enc: Vec<[u8; 4]> = row.iter().map(|&c| rgbe(c)).collect();
            if rle {
                out.extend([2, 2, (w >> 8) as u8, (w & 0xff) as u8]);
                for ch in 0..4 {
                    // Literal runs only (valid RLE stream: count ≤ 128 then bytes).
                    out.push(w as u8);
                    out.extend(enc.iter().map(|p| p[ch]));
                }
            } else {
                out.extend(enc.iter().flatten());
            }
        }
        out
    }

    #[test]
    fn decodes_rle_and_flat_hdr() {
        let px: Vec<[f32; 3]> = (0..8 * 2).map(|i| [0.5 + i as f32, 2.0, 100.0 + i as f32 * 3.0]).collect();
        for rle in [false, true] {
            let (w, h, out) = decode_hdr(&hdr_file(8, 2, &px, rle)).unwrap();
            assert_eq!((w, h), (8, 2));
            for (a, b) in px.iter().zip(&out) {
                // RGBE shares one exponent per pixel: precision is relative to the brightest channel.
                let tol = a[0].max(a[1]).max(a[2]) * 0.01;
                for k in 0..3 {
                    assert!((a[k] - b[k]).abs() <= tol, "rle={rle} {a:?} vs {b:?}");
                }
            }
        }
    }

    #[test]
    fn truncated_hdr_diagnoses() {
        let px = vec![[1.0f32; 3]; 16];
        let mut f = hdr_file(8, 2, &px, true);
        f.truncate(f.len() - 5);
        assert!(decode_hdr(&f).unwrap_err().contains("truncated"));
        assert!(decode_hdr(b"not an hdr").is_err());
    }

    fn env_scene(env: Environment3dSpec, mesh: Mesh3dSpec) -> Scene3dSpec {
        Scene3dSpec {
            camera: Camera3dSpec { position: [0.0, 0.0, 3.0], fov_deg: 40.0, ..Default::default() },
            environment: Some(env),
            meshes: vec![Mesh3dSpec { primitive: "sphere".into(), radius: Some(1.0), segments: Some(96), ..mesh }],
            ..Default::default()
        }
    }

    fn sky(src: &str) -> Environment3dSpec {
        Environment3dSpec { wgsl: Some(src.into()), ..Default::default() }
    }

    #[test]
    fn sky_hook_lights_unlit_scene() {
        let Some(mut r) = gpu() else { return };
        let out = r
            .render_scene(&env_scene(sky("fn sky(dir: vec3f) -> vec3f { return vec3f(1.0); }"), Mesh3dSpec::default()), 64, 64)
            .unwrap();
        assert!(super::super::tests::noisy(&out.diagnostics).is_empty(), "{:?}", out.diagnostics);
        let c = px(&out.bgra, 64, 32, 32);
        assert!(c[2] >= 180 && c[1] >= 180 && c[0] >= 180, "white sky should light a white sphere: {c:?}");
        assert_eq!(px(&out.bgra, 64, 0, 0)[3], 0, "no background unless asked");
    }

    #[test]
    fn mirror_sphere_reflects_env() {
        let Some(mut r) = gpu() else { return };
        let env = sky("fn sky(d: vec3f) -> vec3f { if (d.y > 0.0) { return vec3f(1.0, 0.0, 0.0); } if (d.x > 0.0) { return vec3f(0.0, 1.0, 0.0); } return vec3f(0.0, 0.0, 1.0); }");
        let out = r.render_scene(&env_scene(env, Mesh3dSpec { metalness: 1.0, roughness: 0.05, ..Default::default() }), 96, 96).unwrap();
        assert!(super::super::tests::noisy(&out.diagnostics).is_empty(), "{:?}", out.diagnostics);
        let top = px(&out.bgra, 96, 48, 24);
        assert!(top[2] > top[1] && top[2] > top[0] && top[2] > 100, "top reflects the red sky: {top:?}");
        let lower_right = px(&out.bgra, 96, 66, 66);
        assert!(lower_right[1] > lower_right[2] && lower_right[1] > lower_right[0], "+X below horizon is green: {lower_right:?}");
        let lower_left = px(&out.bgra, 96, 30, 66);
        assert!(lower_left[0] > lower_left[1] && lower_left[0] > lower_left[2], "−X below horizon is blue: {lower_left:?}");
    }

    #[test]
    fn env_background_is_opaque() {
        let Some(mut r) = gpu() else { return };
        let env = Environment3dSpec { background: true, ..sky("fn sky(d: vec3f) -> vec3f { return vec3f(0.2, 0.3, 0.5); }") };
        let out = r.render_scene(&env_scene(env, Mesh3dSpec::default()), 32, 32).unwrap();
        assert!(out.bgra.chunks_exact(4).all(|p| p[3] == 255));
        let corner = px(&out.bgra, 32, 0, 0);
        assert!(corner[0] > corner[2], "background shows the sky color (blue > red): {corner:?}");
    }

    #[test]
    fn bad_sky_hook_reports_environment_source() {
        let Some(mut r) = gpu() else { return };
        let out = r.render_scene(&env_scene(sky("fn sky(d: vec3f) -> vec3f {\n  return d.xy;\n}"), Mesh3dSpec::default()), 16, 16).unwrap();
        let d = out.diagnostics.iter().find(|d| d.code == "wgsl_compile_error").expect("diagnostic");
        assert_eq!(d.source.as_deref(), Some("environment"));
        assert!(d.message.contains("line 2"), "{}", d.message);
    }

    #[test]
    fn equirect_png_and_hdr_maps_light_the_scene() {
        let Some(mut r) = gpu() else { return };
        let png = super::super::textures::tests::write_png("env.png", 4, 2, &[255u8; 4 * 4 * 2]);
        let dir = png.parent().unwrap().to_path_buf();
        let hdr = dir.join("env.hdr");
        std::fs::write(&hdr, hdr_file(8, 4, &[[2.0, 2.0, 2.0]; 32], true)).unwrap();
        for map in [png, hdr] {
            let env = Environment3dSpec { map: Some(map.to_string_lossy().into()), ..Default::default() };
            let out = r.render_scene(&env_scene(env, Mesh3dSpec::default()), 32, 32).unwrap();
            assert!(super::super::tests::noisy(&out.diagnostics).is_empty(), "{map:?}: {:?}", out.diagnostics);
            assert!(px(&out.bgra, 32, 16, 16)[2] > 150, "{map:?}");
        }
        let bad = dir.join("bad.hdr");
        std::fs::write(&bad, b"#?RADIANCE\n\n-Y 2 +X 2\n\x01").unwrap();
        let env = Environment3dSpec { map: Some(bad.to_string_lossy().into()), ..Default::default() };
        let out = r.render_scene(&env_scene(env, Mesh3dSpec::default()), 16, 16).unwrap();
        assert!(out.diagnostics.iter().any(|d| d.code == "asset_decode_failed" && d.source.as_deref() == Some("environment.map")));
    }
}

#[cfg(test)]
mod bend_conformance {
    use super::*;

    fn header(w: u32, h: u32) -> Vec<u8> {
        format!("#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y {h} +X {w}\n").into_bytes()
    }

    fn flat(w: u32, h: u32, px: &[[u8; 4]]) -> Vec<u8> {
        let mut out = header(w, h);
        out.extend(px.iter().flatten());
        out
    }

    fn rle(w: u32, px: &[[u8; 4]]) -> Vec<u8> {
        let mut out = header(w, px.len() as u32 / w);
        for row in px.chunks(w as usize) {
            out.extend([2u8, 2, (w >> 8) as u8, (w & 0xff) as u8]);
            for ch in 0..4 {
                out.push(w as u8);
                out.extend(row.iter().map(|p| p[ch]));
            }
        }
        out
    }

    fn pixels() -> Vec<[u8; 4]> {
        (0..8 * 3)
            .map(|i| [(i * 7) as u8, (200 - i * 5) as u8, (i * 11) as u8, (128 + i) as u8])
            .collect()
    }

    #[test]
    fn rle_and_flat_scanlines_decode_identically() {
        let px = pixels();
        let (w1, h1, a) = decode_hdr(&flat(8, 3, &px)).unwrap();
        let (w2, h2, b) = decode_hdr(&rle(8, &px)).unwrap();
        assert_eq!((w1, h1), (8, 3));
        assert_eq!((w2, h2), (8, 3));
        assert_eq!(a, b);
    }

    #[test]
    fn zero_exponent_decodes_to_black() {
        let (_, _, out) = decode_hdr(&flat(1, 1, &[[10, 20, 30, 0]])).unwrap();
        assert_eq!(out, vec![[0.0, 0.0, 0.0]]);
    }

    #[test]
    fn strict_dimension_bounds_are_enforced() {
        let cases = [(8193u32, 1u32), (1, 4097), (0, 1), (1, 0)];
        for (w, h) in cases {
            let err = decode_hdr(&header(w, h)).unwrap_err();
            assert!(
                err.contains("too large") || err.contains("zero size"),
                "{w}x{h}: {err}"
            );
        }
        // 8192x1 is within the declared bound; the pixel stream is truncated.
        assert!(decode_hdr(&header(8192, 1)).is_err());
    }

    #[test]
    fn overflowing_rle_run_is_rejected() {
        let mut f = header(8, 1);
        f.extend([2, 2, 0, 8]);
        // Channel 0: run of 9 pixels in a width-8 scanline.
        f.extend([129u8 + 8, 7]);
        let err = decode_hdr(&f).unwrap_err();
        assert!(err.contains("corrupt RLE run"), "{err}");
    }

    #[test]
    fn truncated_rle_stream_is_rejected() {
        let mut f = header(8, 1);
        f.extend([2, 2, 0, 8]);
        let err = decode_hdr(&f).unwrap_err();
        assert!(err.contains("truncated"), "{err}");
    }

    #[test]
    fn zero_length_literal_run_is_rejected() {
        let mut f = header(8, 1);
        f.extend([2, 2, 0, 8, 0]);
        let err = decode_hdr(&f).unwrap_err();
        assert!(err.contains("corrupt RLE run"), "{err}");
    }
}
