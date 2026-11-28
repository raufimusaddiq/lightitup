//! Native `wgpu` DX12 3D renderer: linear HDR physically based shading (4× MSAA), tone mapping,
//! premultiplied BGRA readback for the D2D `Canvas3d` node, and agent-facing diagnostics.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use bytemuck::{Pod, Zeroable};
use lightitup_protocol::{Diagnostic, LightKind, Mesh3dSpec, Render3dStats, Scene3dSpec, Side, ToneMapping};
use serde::{Deserialize, Serialize};
use wgpu::util::DeviceExt;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Graphics::Direct3D12::{
    D3D12_HEAP_FLAG_SHARED, D3D12_HEAP_PROPERTIES, D3D12_HEAP_TYPE_DEFAULT, D3D12_RESOURCE_DESC,
    D3D12_RESOURCE_DIMENSION_TEXTURE2D, D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
    D3D12_RESOURCE_FLAG_ALLOW_SIMULTANEOUS_ACCESS, D3D12_RESOURCE_STATE_COMMON,
    D3D12_TEXTURE_LAYOUT_UNKNOWN, ID3D12DeviceChild, ID3D12Resource,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows_core::{Interface, PCWSTR};

mod camera;
mod diagnose;
mod geometry;
mod gltf_load;
mod hooks;
mod ibl;
pub mod picking;
mod post;
mod shadows;
mod textures;

pub(crate) use camera::{cross3, dot3, norm3, sub3};
use camera::{Aabb, ResolvedCamera, mat4_inverse, mat4_trs, normal_matrix, resolve_camera, world_matrix};
use diagnose::{DiagItem, frame_diagnostics};
use geometry::{Geometry, Vertex3d, build_custom, build_primitive, wireframe_indices};
use gltf_load::{EvaluatedPose, ModelCache, ModelMaterial, deform_part_vertices, evaluate_model_pose};
use hooks::{assemble_surface_wgsl, validate_wgsl};
use ibl::{Ibl, SPEC_MIPS};
use post::Bloom;
use shadows::{MAX_SHADOW_CASTERS, light_view_proj};
use textures::{GpuTexture, TextureCache, upload_rgba8};

use crate::RenderError;
use crate::color::parse_color;

pub const SUPPORTED_3D_PRIMITIVES: &[&str] =
    &["box", "sphere", "icosphere", "torus", "cylinder", "cone", "octahedron", "plane", "ring"];

const MAX_LIGHTS: usize = 8;
const MSAA_SAMPLES: u32 = 4;
const HDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const OUTPUT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;
const BG_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const MAX_CACHED_SHADERS: usize = 16;
const MAX_HOOK_MODULES: usize = 32;
const MAX_INSTANCES: usize = 16_384;
const MAX_INSTANCE_CACHE: usize = 128;
const MAX_WIREFRAME_CACHE: usize = 256;
const MAX_DEFORMED_VBS: usize = 128;

const PBR_WGSL: &str = include_str!("shaders/pbr.wgsl");
const SHADOW_WGSL: &str = r#"
struct ShadowPassU { light_vp: mat4x4<f32> };
@group(0) @binding(0) var<uniform> sp: ShadowPassU;
struct MeshModel { model: mat4x4<f32> };
@group(1) @binding(0) var<uniform> mesh: MeshModel;
struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(4) i_m0: vec4<f32>,
    @location(5) i_m1: vec4<f32>,
    @location(6) i_m2: vec4<f32>,
    @location(7) i_m3: vec4<f32>,
};
@vertex
fn vs_main(in: VsIn) -> @builtin(position) vec4<f32> {
    let im = mat4x4<f32>(in.i_m0, in.i_m1, in.i_m2, in.i_m3);
    return sp.light_vp * mesh.model * im * vec4<f32>(in.pos, 1.0);
}
"#;
const POST_WGSL: &str = include_str!("shaders/post.wgsl");
const DEFAULT_SURFACE_HOOK: &str = "fn surface(s: SurfaceIn) -> Surface { return default_surface(s); }";

const FULLSCREEN_WGSL_HEADER: &str = r#"
struct LightItUpUniforms {
    resolution_time: vec4<f32>,
    params0: vec4<f32>,
    params1: vec4<f32>,
    fft: array<vec4<f32>, 4>,
};

@group(0) @binding(0) var<uniform> u: LightItUpUniforms;

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) ndc: vec2<f32>,
};

fn fft_band(idx: u32) -> f32 {
    let i = min(idx, 15u);
    let v = u.fft[i / 4u];
    switch (i % 4u) {
        case 0u: { return v.x; }
        case 1u: { return v.y; }
        case 2u: { return v.z; }
        default: { return v.w; }
    }
}

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>( 3.0,  1.0),
        vec2<f32>(-1.0,  1.0)
    );
    let p = pos[vid];
    var out: VsOut;
    out.clip_pos = vec4<f32>(p, 0.0, 1.0);
    out.ndc = p;
    out.uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return out;
}
"#;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Wgpu3dInfo {
    pub available: bool,
    pub adapter_name: Option<String>,
    pub backend: String,
    pub features: Vec<String>,
    pub primitives: Vec<String>,
    pub error: Option<String>,
}

/// One rendered 3D frame: premultiplied BGRA8 pixels plus what the agent should know about it.
pub struct Rendered3d {
    pub bgra: Vec<u8>,
    pub diagnostics: Vec<Diagnostic>,
    pub stats: Render3dStats,
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable, Default)]
struct GpuLight {
    pos_kind: [f32; 4],
    dir_range: [f32; 4],
    color_intensity: [f32; 4],
    spot_decay: [f32; 4],
    ground: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct SceneUniforms {
    view_proj: [[f32; 4]; 4],
    camera_pos: [f32; 4],
    ambient: [f32; 4],
    counts: [u32; 4],
    /// rgb linear fog color, w mode (0 none, 1 linear near/far, 2 exp²)
    fog_color: [f32; 4],
    /// x density, y near, z far
    fog_params: [f32; 4],
    lights: [GpuLight; MAX_LIGHTS],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct MeshUniforms {
    model: [[f32; 4]; 4],
    normal_c0: [f32; 4],
    normal_c1: [f32; 4],
    normal_c2: [f32; 4],
    base_color: [f32; 4],
    emissive: [f32; 4],
    material: [f32; 4],
    /// x alpha-mask cutoff
    extra: [f32; 4],
    params: [[f32; 4]; 4],
}

/// Per-instance vertex data (step mode Instance): model, normal matrix, linear color.
#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct InstanceRaw {
    model: [[f32; 4]; 4],
    normal: [[f32; 4]; 3],
    color: [f32; 4],
}

const IDENTITY_INSTANCE: InstanceRaw = InstanceRaw {
    model: camera::IDENTITY,
    normal: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]],
    color: [1.0; 4],
};

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct ShadowUniforms {
    vp: [[[f32; 4]; 4]; MAX_SHADOW_CASTERS],
    /// x depth bias, y normal bias (world units), z PCF radius (texels), w texel size.
    params: [[f32; 4]; MAX_SHADOW_CASTERS],
    count: [u32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct EnvUniforms {
    inv_view_proj: [[f32; 4]; 4],
    intensity: f32,
    has_env: u32,
    background: u32,
    max_lod: f32,
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct ShaderUniforms {
    resolution_time: [f32; 4],
    params0: [f32; 4],
    params1: [f32; 4],
    fft: [[f32; 4]; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct PostUniforms {
    exposure: f32,
    mode: u32,
    bloom_strength: f32,
    /// 1 when the display-referred `<shader>` layer should be composited under the tone-mapped scene.
    has_bg: u32,
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

/// sRGB CSS color → linear rgb + alpha. Invalid colors render white and emit `invalid_color`.
pub(crate) fn parse_color_linear(s: &str, source: &str, diags: &mut Vec<Diagnostic>) -> [f32; 4] {
    match parse_color(s) {
        Some(c) => [srgb_to_linear(c.r), srgb_to_linear(c.g), srgb_to_linear(c.b), c.a],
        None => {
            diags.push(
                Diagnostic::error("invalid_color", format!("`{s}` is not a color"))
                    .with_hint("use #rgb, #rrggbb, #rrggbbaa, rgb(), rgba() or hsl()")
                    .with_source(source),
            );
            [1.0, 1.0, 1.0, 1.0]
        }
    }
}

fn request_adapter(instance: &wgpu::Instance) -> Result<wgpu::Adapter, wgpu::RequestAdapterError> {
    pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
        ..Default::default()
    }))
    .or_else(|_| {
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: None,
            force_fallback_adapter: true,
            ..Default::default()
        }))
    })
}

fn request_adapter_for_luid(
    instance: &wgpu::Instance,
    target_luid: Option<(u32, i32)>,
) -> Result<wgpu::Adapter, wgpu::RequestAdapterError> {
    if let Some((low, high)) = target_luid {
        for adp in pollster::block_on(instance.enumerate_adapters(wgpu::Backends::DX12)) {
            let matched = unsafe { adp.as_hal::<wgpu::hal::api::Dx12>() }
                .and_then(|dx| unsafe { dx.raw_adapter().GetDesc2().ok() })
                .is_some_and(|d| d.AdapterLuid.LowPart == low && d.AdapterLuid.HighPart == high);
            if matched {
                return Ok(adp);
            }
        }
    }
    request_adapter(instance)
}

fn dx12_instance() -> wgpu::Instance {
    wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::DX12,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    })
}

/// Probes DX12 `wgpu` GPU availability without instantiating persistent render targets.
pub fn probe_3d_gpu() -> Wgpu3dInfo {
    let primitives = SUPPORTED_3D_PRIMITIVES.iter().map(|s| (*s).to_string()).collect();
    match request_adapter(&dx12_instance()) {
        Ok(adp) => {
            let info = adp.get_info();
            Wgpu3dInfo {
                available: true,
                adapter_name: Some(info.name),
                backend: format!("{:?}", info.backend),
                features: [
                    "msaa-4x", "hdr-linear", "pbr", "tone-mapping", "shadows", "ibl", "bloom", "fog",
                    "gltf", "gltf-anim-skin-morph", "procedural-builders", "surface-hooks",
                    "instancing", "wgsl-custom-shader", "animate-60fps", "picking", "orbit",
                    "zero-copy-dx12", "wireframe", "premultiplied-alpha",
                ]
                    .map(String::from)
                    .to_vec(),
                primitives,
                error: None,
            }
        }
        Err(err) => Wgpu3dInfo {
            available: false,
            adapter_name: None,
            backend: "dx12".into(),
            features: Vec::new(),
            primitives,
            error: Some(format!("{err}")),
        },
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct PipeKey {
    /// 0 = standard material, otherwise the surface-hook module key.
    hook: u64,
    lines: bool,
    side: Side,
    transparent: bool,
}

/// Size-keyed render targets, reused across frames.
struct Targets {
    w: u32,
    h: u32,
    msaa_view: wgpu::TextureView,
    depth_view: wgpu::TextureView,
    hdr_view: wgpu::TextureView,
    bg_view: wgpu::TextureView,
    out_tex: wgpu::Texture,
    out_view: wgpu::TextureView,
}

/// GPU geometry for one primitive/custom mesh shape, cached by its parameters.
#[derive(Clone)]
struct GeoEntry {
    vbuf: wgpu::Buffer,
    ibuf: wgpu::Buffer,
    idx_count: u32,
    aabb: Option<Aabb>,
    /// Build-time diagnostics (e.g. clamped segments), replayed on every cache hit.
    diags: Vec<Diagnostic>,
    used: u64,
}

const MAX_CACHED_GEOMETRY: usize = 256;

fn geometry_key(m: &Mesh3dSpec) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    m.primitive.to_ascii_lowercase().hash(&mut h);
    m.wireframe.hash(&mut h);
    m.segments.hash(&mut h);
    for v in [m.radius, m.height, m.width, m.depth, m.tube, m.inner_radius] {
        v.map(f32::to_bits).hash(&mut h);
    }
    if let Some(g) = &m.geometry {
        for a in [&g.positions, &g.normals, &g.uvs] {
            a.len().hash(&mut h);
            a.iter().for_each(|v| v.to_bits().hash(&mut h));
        }
        g.indices.hash(&mut h);
    }
    h.finish()
}

struct ShadowMaps {
    size: u32,
    sample_view: wgpu::TextureView,
    layer_views: Vec<wgpu::TextureView>,
}

struct InstanceEntry {
    hash: u64,
    buf: wgpu::Buffer,
    cap: u64,
    count: u32,
    used: u64,
}

/// Hardware-accelerated lazy `wgpu` DX12 3D & custom WGSL renderer.
pub struct Wgpu3dRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    mesh_bgl: wgpu::BindGroupLayout,
    shader_bgl: wgpu::BindGroupLayout,
    post_bgl: wgpu::BindGroupLayout,
    mat_bgl: wgpu::BindGroupLayout,
    mat_sampler: wgpu::Sampler,
    textures: TextureCache,
    models: ModelCache,
    geometry: HashMap<u64, GeoEntry>,
    geo_clock: u64,
    white_tex: GpuTexture,
    flat_normal_tex: GpuTexture,
    shadow_bgl: wgpu::BindGroupLayout,
    shadow_pipeline: wgpu::RenderPipeline,
    shadow_sampler: wgpu::Sampler,
    shadow_maps: Option<ShadowMaps>,
    ibl: Ibl,
    bloom: Bloom,
    env_sampler: wgpu::Sampler,
    env_bg_pipeline: Option<wgpu::RenderPipeline>,
    default_mat_bg: wgpu::BindGroup,
    mesh_layout: wgpu::PipelineLayout,
    pbr_module: wgpu::ShaderModule,
    mesh_pipelines: HashMap<PipeKey, wgpu::RenderPipeline>,
    hook_modules: HashMap<u64, (wgpu::ShaderModule, u64)>,
    hook_errors: HashMap<u64, Diagnostic>,
    hook_clock: u64,
    identity_instance: wgpu::Buffer,
    post_pipeline: wgpu::RenderPipeline,
    shader_cache: HashMap<u64, wgpu::RenderPipeline>,
    targets: Option<Targets>,
    uniform_stride: u64,
    scene_buf: wgpu::Buffer,
    scene_bg: wgpu::BindGroup,
    mesh_ubuf: wgpu::Buffer,
    mesh_ubuf_cap: u64,
    mesh_bg: wgpu::BindGroup,
    post_buf: wgpu::Buffer,
    shadow_buf: wgpu::Buffer,
    env_buf: wgpu::Buffer,
    shader_buf: wgpu::Buffer,
    shader_bg: wgpu::BindGroup,
    shadow_pass_bufs: Vec<wgpu::Buffer>,
    shadow_pass_bgs: Vec<wgpu::BindGroup>,
    readback_buf: Option<(wgpu::Buffer, u64)>,
    instance_cache: HashMap<(usize, String), InstanceEntry>,
    wireframe_cache: HashMap<u64, (wgpu::Buffer, u32, u64)>,
    deformed_vbs: HashMap<(u64, usize, usize), (wgpu::Buffer, u64, u64)>,
    deform_scratch: Vec<Vertex3d>,
    misc_clock: u64,
}

fn uniform_entry(binding: u32, dynamic: bool, min: Option<u64>) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: dynamic,
            min_binding_size: min.and_then(wgpu::BufferSize::new),
        },
        count: None,
    }
}

fn cube_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::Cube,
            multisampled: false,
        },
        count: None,
    }
}

fn texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

const PREMULTIPLIED: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    },
};

fn fullscreen_pipeline(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
    msaa_depth: bool,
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
            targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: msaa_depth.then(|| wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: if msaa_depth { MSAA_SAMPLES } else { 1 },
            mask: !0,
            alpha_to_coverage_enabled: false,
        },
        multiview_mask: None,
        cache: None,
    })
}

impl Wgpu3dRenderer {
    pub fn new() -> Result<Self, RenderError> {
        Self::new_with_luid(None)
    }

    pub fn new_with_luid(target_luid: Option<(u32, i32)>) -> Result<Self, RenderError> {
        let adapter = request_adapter_for_luid(&dx12_instance(), target_luid)
            .map_err(|e| RenderError::Message(format!("wgpu adapter request failed: {e}")))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("LightItUp-wgpu-3d"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults(),
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            trace: wgpu::Trace::Off,
            ..Default::default()
        }))
        .map_err(|e| RenderError::Message(format!("wgpu device creation failed: {e}")))?;

        let min_align = device.limits().min_uniform_buffer_offset_alignment.max(256) as u64;
        let mesh_size = std::mem::size_of::<MeshUniforms>() as u64;
        let uniform_stride = mesh_size.div_ceil(min_align) * min_align;

        let bgl = |label: &str, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries })
        };
        let scene_bgl = bgl("scene_bgl", &[uniform_entry(0, false, None)]);
        let mesh_bgl = bgl("mesh_bgl", &[uniform_entry(0, true, Some(mesh_size))]);
        let shader_bgl = bgl("shader_bgl", &[uniform_entry(0, false, None)]);
        let post_bgl = bgl(
            "post_bgl",
            &[
                texture_entry(0),
                uniform_entry(1, false, None),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                texture_entry(4),
            ],
        );
        let mut mat_entries = vec![wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        }];
        for b in 1..=6 {
            mat_entries.push(wgpu::BindGroupLayoutEntry {
                binding: b,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            });
        }
        let mat_bgl = bgl("mat_bgl", &mat_entries);
        let mat_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("mat_sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let white_tex = upload_rgba8(&device, &queue, 1, 1, vec![255; 4], false, "white_1x1");
        let flat_normal_tex = upload_rgba8(&device, &queue, 1, 1, vec![128, 128, 255, 255], false, "flat_normal_1x1");

        let pl = |label: &str, groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let shadow_bgl = bgl(
            "shadow_bgl",
            &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
                uniform_entry(2, false, None),
                cube_entry(3),
                cube_entry(4),
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                uniform_entry(7, false, None),
                cube_entry(8),
            ],
        );
        let shadow_pass_bgl = bgl("shadow_pass_bgl", &[uniform_entry(0, false, None)]);
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow_cmp"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let shadow_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shadow_wgsl"),
            source: wgpu::ShaderSource::Wgsl(SHADOW_WGSL.into()),
        });
        let shadow_layout = pl("shadow_pl", &[Some(&shadow_pass_bgl), Some(&mesh_bgl)]);
        let shadow_pipeline = {
            let attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x4];
            let inst_attrs = wgpu::vertex_attr_array![
                4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4,
                8 => Float32x4, 9 => Float32x4, 10 => Float32x4, 11 => Float32x4
            ];
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("shadow"),
                layout: Some(&shadow_layout),
                vertex: wgpu::VertexState {
                    module: &shadow_module,
                    entry_point: Some("vs_main"),
                    buffers: &[
                        Some(wgpu::VertexBufferLayout {
                            array_stride: std::mem::size_of::<Vertex3d>() as u64,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &attrs,
                        }),
                        Some(wgpu::VertexBufferLayout {
                            array_stride: std::mem::size_of::<InstanceRaw>() as u64,
                            step_mode: wgpu::VertexStepMode::Instance,
                            attributes: &inst_attrs,
                        }),
                    ],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: None,
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let mesh_layout = pl("mesh_pl", &[Some(&scene_bgl), Some(&mesh_bgl), Some(&mat_bgl), Some(&shadow_bgl)]);
        let module = |label: &str, src: String| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(src.into()),
            })
        };
        let pbr_module = module("pbr_wgsl", PBR_WGSL.replace("//__SURFACE_HOOK__", DEFAULT_SURFACE_HOOK));
        let post_module = module("post_wgsl", POST_WGSL.to_string());
        let post_pipeline =
            fullscreen_pipeline(&device, "post", &pl("post_pl", &[Some(&post_bgl)]), &post_module, OUTPUT_FORMAT, None, false);

        let ibl = Ibl::new(&device);
        let bloom = Bloom::new(&device);
        let env_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("env_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let default_mat_bg = {
            let mut entries = vec![wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Sampler(&mat_sampler) }];
            for b in 1..=6u32 {
                let v = if b == 2 { &flat_normal_tex.view } else { &white_tex.view };
                entries.push(wgpu::BindGroupEntry { binding: b, resource: wgpu::BindingResource::TextureView(v) });
            }
            device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("default_mat_bg"), layout: &mat_bgl, entries: &entries })
        };
        let identity_instance = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("identity_instance"),
            contents: bytemuck::bytes_of(&IDENTITY_INSTANCE),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let make_ubuf = |label: &str, size: u64| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let scene_buf = make_ubuf("scene_u", std::mem::size_of::<SceneUniforms>() as u64);
        let scene_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene_bg"),
            layout: &scene_bgl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: scene_buf.as_entire_binding() }],
        });
        let mesh_ubuf_cap = uniform_stride * 32;
        let mesh_ubuf = make_ubuf("mesh_u", mesh_ubuf_cap);
        let mesh_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("mesh_bg"),
            layout: &mesh_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &mesh_ubuf,
                    offset: 0,
                    size: wgpu::BufferSize::new(mesh_size),
                }),
            }],
        });
        let post_buf = make_ubuf("post_u", std::mem::size_of::<PostUniforms>() as u64);
        let shadow_buf = make_ubuf("shadow_u", std::mem::size_of::<ShadowUniforms>() as u64);
        let env_buf = make_ubuf("env_u", std::mem::size_of::<EnvUniforms>() as u64);
        let shader_buf = make_ubuf("shader_u", std::mem::size_of::<ShaderUniforms>() as u64);
        let shader_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shader_bg"),
            layout: &shader_bgl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: shader_buf.as_entire_binding() }],
        });
        let mut shadow_pass_bufs = Vec::with_capacity(MAX_SHADOW_CASTERS);
        let mut shadow_pass_bgs = Vec::with_capacity(MAX_SHADOW_CASTERS);
        for _ in 0..MAX_SHADOW_CASTERS {
            let b = make_ubuf("shadow_pass_u", 64);
            let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("shadow_pass_bg"),
                layout: &shadow_pass_bgl,
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: b.as_entire_binding() }],
            });
            shadow_pass_bufs.push(b);
            shadow_pass_bgs.push(bg);
        }

        Ok(Self {
            device,
            queue,
            mesh_bgl,
            shader_bgl,
            post_bgl,
            mat_bgl,
            mat_sampler,
            textures: TextureCache::default(),
            models: ModelCache::default(),
            geometry: HashMap::new(),
            geo_clock: 0,
            white_tex,
            flat_normal_tex,
            shadow_bgl,
            shadow_pipeline,
            shadow_sampler,
            shadow_maps: None,
            ibl,
            bloom,
            env_sampler,
            env_bg_pipeline: None,
            default_mat_bg,
            mesh_layout,
            pbr_module,
            mesh_pipelines: HashMap::new(),
            hook_modules: HashMap::new(),
            hook_errors: HashMap::new(),
            hook_clock: 0,
            identity_instance,
            post_pipeline,
            shader_cache: HashMap::new(),
            targets: None,
            uniform_stride,
            scene_buf,
            scene_bg,
            mesh_ubuf,
            mesh_ubuf_cap,
            mesh_bg,
            post_buf,
            shadow_buf,
            env_buf,
            shader_buf,
            shader_bg,
            shadow_pass_bufs,
            shadow_pass_bgs,
            readback_buf: None,
            instance_cache: HashMap::new(),
            wireframe_cache: HashMap::new(),
            deformed_vbs: HashMap::new(),
            deform_scratch: Vec::new(),
            misc_clock: 0,
        })
    }

    fn mesh_pipeline(&mut self, key: PipeKey) -> wgpu::RenderPipeline {
        if let Some(p) = self.mesh_pipelines.get(&key) {
            return p.clone();
        }
        let attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x4];
        let inst_attrs = wgpu::vertex_attr_array![
            4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4,
            8 => Float32x4, 9 => Float32x4, 10 => Float32x4, 11 => Float32x4
        ];
        let layouts = [
            Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Vertex3d>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &attrs,
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<InstanceRaw>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &inst_attrs,
            }),
        ];
        let module = if key.hook == 0 { &self.pbr_module } else { &self.hook_modules[&key.hook].0 };
        let cull_mode = match (key.lines, key.side) {
            (true, _) | (_, Side::Double) => None,
            (_, Side::Front) => Some(wgpu::Face::Back),
            (_, Side::Back) => Some(wgpu::Face::Front),
        };
        let p = self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("lightitup_pbr"),
            layout: Some(&self.mesh_layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("vs_main"),
                buffers: &layouts,
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: HDR_FORMAT,
                    blend: Some(PREMULTIPLIED),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: if key.lines { wgpu::PrimitiveTopology::LineList } else { wgpu::PrimitiveTopology::TriangleList },
                front_face: wgpu::FrontFace::Ccw,
                cull_mode,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(!key.transparent),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState { count: MSAA_SAMPLES, mask: !0, alpha_to_coverage_enabled: false },
            multiview_mask: None,
            cache: None,
        });
        self.mesh_pipelines.insert(key, p.clone());
        p
    }

    /// Environment background pipeline, compiled on first use.
    fn env_bg_pipeline(&mut self) -> wgpu::RenderPipeline {
        if let Some(p) = &self.env_bg_pipeline {
            return p.clone();
        }
        let p = self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("env_background"),
            layout: Some(&self.mesh_layout),
            vertex: wgpu::VertexState {
                module: &self.pbr_module,
                entry_point: Some("vs_bg"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &self.pbr_module,
                entry_point: Some("fs_bg"),
                targets: &[Some(wgpu::ColorTargetState { format: HDR_FORMAT, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState { count: MSAA_SAMPLES, mask: !0, alpha_to_coverage_enabled: false },
            multiview_mask: None,
            cache: None,
        });
        self.env_bg_pipeline = Some(p.clone());
        p
    }

    /// Compiles (or reuses) an agent surface hook; `None` + diagnostic when it doesn't compile.
    fn hook_module(&mut self, agent: &str, source: &str, diags: &mut Vec<Diagnostic>) -> Option<u64> {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        agent.hash(&mut h);
        let key = h.finish() | 1;
        self.hook_clock += 1;
        if let Some(entry) = self.hook_modules.get_mut(&key) {
            entry.1 = self.hook_clock;
            return Some(key);
        }
        if let Some(d) = self.hook_errors.get(&key) {
            diags.push(d.clone().with_source(source));
            return None;
        }
        let (src, prefix) = assemble_surface_wgsl(agent);
        let checked = validate_wgsl(&src, prefix, agent, source).and_then(|()| {
            // Backstop: wgpu's own validation (backend limits naga's front end doesn't know).
            let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
            let module = self.device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("surface_hook"),
                source: wgpu::ShaderSource::Wgsl(src.into()),
            });
            match pollster::block_on(scope.pop()) {
                Some(e) => Err(Diagnostic::error("wgsl_compile_error", e.to_string()).with_source(source)),
                None => Ok(module),
            }
        });
        match checked {
            Ok(module) => {
                self.hook_modules.insert(key, (module, self.hook_clock));
                if self.hook_modules.len() > MAX_HOOK_MODULES
                    && let Some(old) = self.hook_modules.iter().min_by_key(|(_, (_, used))| *used).map(|(k, _)| *k)
                {
                    self.hook_modules.remove(&old);
                    self.mesh_pipelines.retain(|k, _| k.hook != old);
                }
                Some(key)
            }
            Err(d) => {
                if self.hook_errors.len() > 64 {
                    self.hook_errors.clear();
                }
                self.hook_errors.insert(key, d.clone());
                diags.push(d);
                None
            }
        }
    }

    fn get_or_compile_shader(&mut self, wgsl: &str) -> Result<wgpu::RenderPipeline, String> {
        let assembled = assemble_custom_wgsl(wgsl);
        let mut h = std::collections::hash_map::DefaultHasher::new();
        assembled.hash(&mut h);
        let key = h.finish();
        if let Some(p) = self.shader_cache.get(&key) {
            return Ok(p.clone());
        }
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = self.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("custom_wgsl"),
            source: wgpu::ShaderSource::Wgsl(assembled.into()),
        });
        let layout = self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("custom_wgsl_pl"),
            bind_group_layouts: &[Some(&self.shader_bgl)],
            immediate_size: 0,
        });
        let pipeline = fullscreen_pipeline(
            &self.device,
            "custom_wgsl",
            &layout,
            &module,
            BG_FORMAT,
            Some(wgpu::BlendState::ALPHA_BLENDING),
            false,
        );
        if let Some(err) = pollster::block_on(scope.pop()) {
            return Err(err.to_string());
        }
        if self.shader_cache.len() >= MAX_CACHED_SHADERS {
            self.shader_cache.clear();
        }
        self.shader_cache.insert(key, pipeline.clone());
        Ok(pipeline)
    }

    fn ensure_targets(&mut self, w: u32, h: u32) {
        if self.targets.as_ref().is_some_and(|t| t.w == w && t.h == h) {
            return;
        }
        let tex = |label: &str, format, samples, usage, view_formats: &[wgpu::TextureFormat]| {
            self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats,
            })
        };
        let rt = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let rt_bind = rt | wgpu::TextureUsages::TEXTURE_BINDING;
        let msaa = tex("3d_msaa", HDR_FORMAT, MSAA_SAMPLES, rt, &[]);
        let depth = tex("3d_depth", DEPTH_FORMAT, MSAA_SAMPLES, rt, &[]);
        let hdr = tex("3d_hdr", HDR_FORMAT, 1, rt_bind, &[]);
        let bg = tex("3d_bg", BG_FORMAT, 1, rt_bind, &[]);
        let out_tex = tex("3d_out", OUTPUT_FORMAT, 1, rt | wgpu::TextureUsages::COPY_SRC, &[]);
        let view = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor::default());
        self.targets = Some(Targets {
            w,
            h,
            msaa_view: view(&msaa),
            depth_view: view(&depth),
            hdr_view: view(&hdr),
            bg_view: view(&bg),
            out_view: view(&out_tex),
            out_tex,
        });
    }

    pub fn create_shared_dx12_target(
        &self,
        width: u32,
        height: u32,
    ) -> Result<(wgpu::Texture, wgpu::TextureView, HANDLE), RenderError> {
        let w = width.clamp(1, 4096);
        let h = height.clamp(1, 4096);
        let hal_dev = unsafe { self.device.as_hal::<wgpu::hal::api::Dx12>() }
            .ok_or_else(|| RenderError::Message("wgpu device is not DX12".into()))?;
        let raw_dev = hal_dev.raw_device();
        let heap_props = D3D12_HEAP_PROPERTIES {
            Type: D3D12_HEAP_TYPE_DEFAULT,
            CPUPageProperty: windows::Win32::Graphics::Direct3D12::D3D12_CPU_PAGE_PROPERTY_UNKNOWN,
            MemoryPoolPreference: windows::Win32::Graphics::Direct3D12::D3D12_MEMORY_POOL_UNKNOWN,
            CreationNodeMask: 0,
            VisibleNodeMask: 0,
        };
        let res_desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Alignment: 0,
            Width: w as u64,
            Height: h,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
            Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET | D3D12_RESOURCE_FLAG_ALLOW_SIMULTANEOUS_ACCESS,
        };
        let mut raw_res: Option<ID3D12Resource> = None;
        unsafe {
            raw_dev
                .CreateCommittedResource(
                    &heap_props,
                    D3D12_HEAP_FLAG_SHARED,
                    &res_desc,
                    D3D12_RESOURCE_STATE_COMMON,
                    None,
                    &mut raw_res,
                )
                .map_err(|e| RenderError::Message(format!("D3D12 CreateCommittedResource shared failed: {e}")))?;
        }
        let raw_res = raw_res.ok_or_else(|| RenderError::Message("D3D12 shared resource null".into()))?;
        let dev_child: ID3D12DeviceChild = raw_res
            .cast()
            .map_err(|e| RenderError::Message(format!("D3D12 resource cast failed: {e}")))?;
        let handle = unsafe {
            raw_dev
                .CreateSharedHandle(&dev_child, None, 0x1000_0000, PCWSTR::null())
                .map_err(|e| RenderError::Message(format!("D3D12 CreateSharedHandle failed: {e}")))?
        };
        let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        let hal_tex = unsafe {
            wgpu::hal::dx12::Device::texture_from_raw(
                raw_res,
                OUTPUT_FORMAT,
                wgpu::TextureDimension::D2,
                size,
                1,
                1,
            )
        };
        let tex_desc = wgpu::TextureDescriptor {
            label: Some("3d_shared_out"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: OUTPUT_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        };
        let tex = unsafe {
            self.device.create_texture_from_hal::<wgpu::hal::api::Dx12>(
                hal_tex,
                &tex_desc,
                wgpu::wgt::TextureUses::PRESENT,
            )
        };
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        Ok((tex, view, handle))
    }

    /// Renders `scene` directly into a shared D3D12 texture view with zero CPU readback.
    pub fn render_scene_into_shared(
        &mut self,
        scene: &Scene3dSpec,
        width: u32,
        height: u32,
        shared_tex: &wgpu::Texture,
        shared_view: &wgpu::TextureView,
    ) -> Result<(Vec<Diagnostic>, Render3dStats), RenderError> {
        let t0 = std::time::Instant::now();
        let w = width.clamp(1, 4096);
        let h = height.clamp(1, 4096);
        let mut diags = Vec::new();
        let mut stats = Render3dStats::default();
        let (mut encoder, _cam, _items) =
            self.encode_scene(scene, w, h, Some(shared_view), &mut diags, &mut stats);
        encoder.transition_resources(
            std::iter::empty(),
            std::iter::once(wgpu::wgt::TextureTransition {
                texture: shared_tex,
                selector: None,
                state: wgpu::wgt::TextureUses::PRESENT,
            }),
        );
        self.queue.submit(std::iter::once(encoder.finish()));
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        stats.render3d_ms = t0.elapsed().as_secs_f64() * 1000.0;
        Ok((diags, stats))
    }

    /// Renders `scene` via hardware `wgpu` DX12. Agent mistakes become diagnostics, never errors;
    /// `Err` means the GPU itself failed.
    pub fn render_scene(&mut self, scene: &Scene3dSpec, width: u32, height: u32) -> Result<Rendered3d, RenderError> {
        let t0 = std::time::Instant::now();
        let w = width.clamp(1, 4096);
        let h = height.clamp(1, 4096);
        let mut diags = Vec::new();
        let mut stats = Render3dStats::default();
        let (encoder, cam, items) = self.encode_scene(scene, w, h, None, &mut diags, &mut stats);
        let bgra = self.read_back(encoder, w, h)?;
        diags.extend(frame_diagnostics(&bgra, scene, &cam, &items));
        stats.render3d_ms = t0.elapsed().as_secs_f64() * 1000.0;
        Ok(Rendered3d { bgra, diagnostics: diags, stats })
    }

    fn encode_scene(
        &mut self,
        scene: &Scene3dSpec,
        w: u32,
        h: u32,
        out_override: Option<&wgpu::TextureView>,
        diags: &mut Vec<Diagnostic>,
        stats: &mut Render3dStats,
    ) -> (wgpu::CommandEncoder, ResolvedCamera, Vec<DiagItem>) {
        self.ensure_targets(w, h);

        // Fullscreen `<shader>` layer (display-referred sRGB) rendered into its own texture.
        let bg_pipeline = match &scene.shader {
            Some(sh) if !sh.wgsl.trim().is_empty() => match self.get_or_compile_shader(&sh.wgsl) {
                Ok(p) => Some((p, sh)),
                Err(e) => {
                    diags.push(
                        Diagnostic::error("wgsl_compile_error", e)
                            .with_hint("the <shader> body is the inside of `fn fs_main(in: VsOut) -> vec4<f32>`; see the SDK guide")
                            .with_source("shader"),
                    );
                    None
                }
            },
            _ => None,
        };

        struct Draw {
            pipeline: wgpu::RenderPipeline,
            vbuf: wgpu::Buffer,
            ibuf: wgpu::Buffer,
            inst: Option<wgpu::Buffer>,
            inst_count: u32,
            idx_count: u32,
            dyn_offset: u32,
            mat_bg: wgpu::BindGroup,
            depth: f32,
            transparent: bool,
            casts: bool,
            receives: bool,
            aabb: Option<Aabb>,
            key: Option<String>,
            src: String,
            flat: bool,
            center: [f32; 3],
        }
        let mut draws: Vec<Draw> = Vec::with_capacity(scene.meshes.len());
        let mut mesh_bytes: Vec<u8> = Vec::new();
        struct Part {
            vbuf: wgpu::Buffer,
            ibuf: wgpu::Buffer,
            idx_count: u32,
            local: camera::M4,
            local_aabb: Option<Aabb>,
            material: Option<std::sync::Arc<ModelMaterial>>,
        }
        let empty_pose = EvaluatedPose {
            node_worlds: Vec::new(),
            node_weights: Vec::new(),
            skin_matrices: Vec::new(),
        };
        for (idx, m) in scene.meshes.iter().enumerate() {
            let who = m.key.clone().unwrap_or_else(|| idx.to_string());
            let src = format!("mesh:{who}");
            let model = world_matrix(&m.parents, m.position, m.rotation_deg, m.scale);
            if !camera::is_finite_m4(&model) {
                diags.push(
                    Diagnostic::error("non_finite_value", "position/rotation/scale contains NaN or Infinity; mesh skipped")
                        .with_source(src),
                );
                continue;
            }
            let parts: Vec<Part> = if let Some(uri) = m.model.as_deref() {
                let Some(lm) = self.models.get(&self.device, &self.queue, uri, diags, &format!("{src}.model")) else { continue };
                let mut uh = std::collections::hash_map::DefaultHasher::new();
                uri.hash(&mut uh);
                let uri_hash = uh.finish();
                let anim_active = !lm.animations.is_empty() && (m.animation.is_some() || m.animation_time.is_some());
                let anim_t = m.animation_time.unwrap_or_else(|| scene.time.unwrap_or(0.0));
                let pose = anim_active.then(|| {
                    evaluate_model_pose(&lm, m.animation.as_deref(), anim_t, m.animation_speed, m.animation_loop)
                });
                lm.parts
                    .iter()
                    .enumerate()
                    .map(|(part_idx, p)| {
                        let (ibuf, idx_count) = if m.wireframe {
                            ensure_wireframe_ib(
                                &self.device,
                                &mut self.wireframe_cache,
                                &mut self.misc_clock,
                                uri_hash ^ (part_idx as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15),
                                &p.indices,
                                "model",
                            )
                        } else {
                            (p.ibuf.clone(), p.indices.len() as u32)
                        };
                        let local = pose
                            .as_ref()
                            .and_then(|ep| ep.node_worlds.get(p.node_index).copied())
                            .unwrap_or(p.local);
                        let use_deform = p.has_deformers() && (anim_active || !m.morph_weights.is_empty());
                        let (vbuf, local_aabb) = if use_deform {
                            let mp = pose.as_ref().unwrap_or(&empty_pose);
                            deform_part_vertices(p, mp, &m.morph_weights, &mut self.deform_scratch);
                            let aabb = Aabb::from_points(self.deform_scratch.iter().map(|v| v.position));
                            let vb = ensure_deformed_vb(
                                &self.device,
                                &self.queue,
                                &mut self.deformed_vbs,
                                &mut self.misc_clock,
                                (uri_hash, idx, part_idx),
                                &self.deform_scratch,
                            );
                            (vb, aabb.or(p.local_aabb))
                        } else {
                            (p.vbuf.clone(), p.local_aabb)
                        };
                        Part {
                            vbuf,
                            ibuf,
                            idx_count,
                            local,
                            local_aabb,
                            material: Some(p.material.clone()),
                        }
                    })
                    .collect()
            } else if m.primitive.eq_ignore_ascii_case("model") {
                diags.push(Diagnostic::error("invalid_value", "primitive \"model\" needs a `model` URI").with_hint("use ctx.model(\"asset://file.glb\")").with_source(src));
                continue;
            } else {
                let key = geometry_key(m);
                self.geo_clock += 1;
                let entry = match self.geometry.get_mut(&key) {
                    Some(e) => {
                        e.used = self.geo_clock;
                        Some(e.clone())
                    }
                    None => {
                        let mut gd = Vec::new();
                        let geo = match &m.geometry {
                            Some(g) => build_custom(g, &mut gd),
                            None => build_primitive(m, &mut gd),
                        };
                        let entry = geo.map(|geo| {
                            let (ibuf, idx_count) = if m.wireframe {
                                let li = wireframe_indices(&geo, &m.primitive);
                                let n = li.len() as u32;
                                (self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("mesh_lines"), contents: bytemuck::cast_slice(&li), usage: wgpu::BufferUsages::INDEX }), n)
                            } else {
                                let n = geo.indices.len() as u32;
                                (self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("mesh_ib"), contents: bytemuck::cast_slice(&geo.indices), usage: wgpu::BufferUsages::INDEX }), n)
                            };
                            GeoEntry {
                                vbuf: self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                                    label: Some("mesh_vb"),
                                    contents: bytemuck::cast_slice(&geo.vertices),
                                    usage: wgpu::BufferUsages::VERTEX,
                                }),
                                ibuf,
                                idx_count,
                                aabb: Aabb::from_points(geo.vertices.iter().map(|v| v.position)),
                                diags: gd.clone(),
                                used: self.geo_clock,
                            }
                        });
                        match &entry {
                            Some(e) => {
                                if self.geometry.len() >= MAX_CACHED_GEOMETRY
                                    && let Some(old) = self.geometry.iter().min_by_key(|(_, e)| e.used).map(|(k, _)| *k)
                                {
                                    self.geometry.remove(&old);
                                }
                                self.geometry.insert(key, e.clone());
                            }
                            None => diags.extend(gd.into_iter().map(|d| if d.source.is_none() { d.with_source(src.clone()) } else { d })),
                        }
                        entry
                    }
                };
                let Some(entry) = entry else { continue };
                diags.extend(entry.diags.iter().cloned().map(|d| if d.source.is_none() { d.with_source(src.clone()) } else { d }));
                vec![Part {
                    vbuf: entry.vbuf,
                    ibuf: entry.ibuf,
                    idx_count: entry.idx_count,
                    local: camera::IDENTITY,
                    local_aabb: entry.aabb,
                    material: None,
                }]
            };
            let (inst, inst_count) = match self.instance_buffer(idx, m, &src, diags) {
                Some(v) => v,
                None => continue,
            };
            let hook = match m.wgsl.as_deref().map(str::trim).filter(|w| !w.is_empty()) {
                Some(agent) => self.hook_module(agent, &src, diags).ok_or(()),
                None => Ok(0),
            };
            // Standard-material maps (glTF parts bring their own).
            let mesh_maps = if parts.iter().any(|p| p.material.is_none()) {
                let mut tex = |uri: &Option<String>, srgb: bool, field: &str| {
                    uri.as_deref().and_then(|u| self.textures.get(&self.device, &self.queue, u, srgb, diags, &format!("{src}.{field}")))
                };
                [
                    tex(&m.map, true, "map"),
                    tex(&m.normal_map, false, "normalMap"),
                    tex(&m.roughness_map, false, "roughnessMap"),
                    tex(&m.metalness_map, false, "metalnessMap"),
                    tex(&m.emissive_map, true, "emissiveMap"),
                    tex(&m.ao_map, false, "aoMap"),
                ]
            } else {
                Default::default()
            };
            for part in parts {
                let world = camera::mat4_mul(&model, &part.local);
                let mut mu = match &part.material {
                    None => pack_mesh_uniforms(m, &world, &src, diags),
                    Some(mm) => pack_model_uniforms(mm, &world, m),
                };
                let maps = part.material.as_ref().map(|mm| mm.maps.clone()).unwrap_or_else(|| mesh_maps.clone());
                let mut flags = 0u32;
                if maps[1].is_some() {
                    flags |= 1; // FLAG_NORMAL_MAP
                }
                if m.receive_shadow {
                    flags |= 2; // FLAG_RECEIVE_SHADOW
                }
                if let Some(cutoff) = part.material.as_ref().and_then(|mm| mm.alpha_cutoff) {
                    flags |= 4; // FLAG_ALPHA_MASK
                    mu.extra[0] = cutoff;
                }
                mu.material[3] = flags as f32;
                if hook.is_err() {
                    // Failed hook: unmistakable magenta debug material for this mesh only.
                    mu.base_color = [0.0, 0.0, 0.0, 1.0];
                    mu.emissive = [1.0, 0.0, 1.0, 0.0];
                    mu.material = [0.0, 1.0, 1.0, 0.0];
                }
                let mat_bg = if maps.iter().all(Option::is_none) {
                    self.default_mat_bg.clone()
                } else {
                    let mut entries = vec![wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Sampler(&self.mat_sampler) }];
                    for (i, t) in maps.iter().enumerate() {
                        let fallback = if i == 1 { &self.flat_normal_tex } else { &self.white_tex };
                        let view = t.as_deref().map(|t| &t.view).unwrap_or(&fallback.view);
                        entries.push(wgpu::BindGroupEntry { binding: i as u32 + 1, resource: wgpu::BindingResource::TextureView(view) });
                    }
                    self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("mat_bg"), layout: &self.mat_bgl, entries: &entries })
                };
                let offset = draws.len() * self.uniform_stride as usize;
                mesh_bytes.resize(offset + self.uniform_stride as usize, 0);
                let raw = bytemuck::bytes_of(&mu);
                mesh_bytes[offset..offset + raw.len()].copy_from_slice(raw);

                let blend = part.material.as_ref().is_some_and(|mm| mm.blend);
                let transparent = m.transparent || blend || mu.base_color[3] < 1.0;
                let side = if part.material.as_ref().is_some_and(|mm| mm.double_sided) { Side::Double } else { m.side };
                let pipeline = self.mesh_pipeline(PipeKey { hook: hook.unwrap_or(0), lines: m.wireframe, side, transparent });
                let center = camera::transform_point(&world, [0.0; 3]);
                if !m.wireframe {
                    stats.triangles += part.idx_count as u64 / 3 * inst_count as u64;
                }
                draws.push(Draw {
                    pipeline,
                    vbuf: part.vbuf,
                    ibuf: part.ibuf,
                    inst: inst.clone(),
                    inst_count,
                    idx_count: part.idx_count,
                    dyn_offset: offset as u32,
                    mat_bg,
                    depth: 0.0,
                    key: m.key.clone(),
                    src: src.clone(),
                    flat: matches!(m.primitive.to_ascii_lowercase().as_str(), "plane" | "ring"),
                    center,
                    transparent,
                    casts: m.cast_shadow && !m.wireframe,
                    receives: m.receive_shadow,
                    aabb: part.local_aabb.map(|local| {
                        if m.instances.is_empty() {
                            local.transform(&world)
                        } else {
                            m.instances
                                .iter()
                                .take(MAX_INSTANCES)
                                .map(|i| local.transform(&camera::mat4_mul(&world, &mat4_trs(i.position, i.rotation_deg, i.scale))))
                                .filter(|b| b.min.iter().chain(&b.max).all(|v| v.is_finite()))
                                .reduce(Aabb::union)
                                .unwrap_or_else(|| local.transform(&world))
                        }
                    }),
                });
            }
        }
        if mesh_bytes.is_empty() {
            mesh_bytes.resize(self.uniform_stride as usize, 0);
        }
        let fit_bounds: Vec<(Option<&str>, Aabb)> = draws.iter().filter_map(|d| d.aabb.map(|b| (d.key.as_deref(), b))).collect();
        let cam = resolve_camera(&scene.camera, w as f32 / h as f32, &fit_bounds, diags);
        for d in &mut draws {
            let v = sub3(d.center, cam.position);
            d.depth = dot3(v, v);
        }
        let (su, casters) = pack_scene_uniforms(scene, &cam, diags);
        let map_size = casters.first().map(|l| l.shadow_map_size.clamp(256, 4096)).unwrap_or(1);
        self.ensure_shadow_maps(map_size);
        let env_maps = scene.environment.as_ref().and_then(|e| self.ibl.get(&self.device, &self.queue, e, diags));
        let env_u = EnvUniforms {
            inv_view_proj: mat4_inverse(&su.view_proj),
            intensity: scene.environment.as_ref().map(|e| e.intensity.max(0.0)).unwrap_or(0.0),
            has_env: u32::from(env_maps.is_some()),
            background: u32::from(env_maps.is_some() && scene.environment.as_ref().is_some_and(|e| e.background)),
            max_lod: (SPEC_MIPS - 1) as f32,
        };
        let env = env_maps.unwrap_or_else(|| self.ibl.dummy.clone());
        let env_bg_pipeline = (env_u.background != 0).then(|| self.env_bg_pipeline());
        self.queue.write_buffer(&self.scene_buf, 0, bytemuck::bytes_of(&su));

        // Opaque first, then transparent back-to-front.
        draws.sort_by(|a, b| a.transparent.cmp(&b.transparent).then(if a.transparent {
            b.depth.total_cmp(&a.depth)
        } else {
            std::cmp::Ordering::Equal
        }));
        stats.draw_calls = draws.len() as u32;

        let mesh_need = mesh_bytes.len() as u64;
        if mesh_need > self.mesh_ubuf_cap {
            let new_cap = mesh_need.next_power_of_two().max(self.uniform_stride * 32);
            self.mesh_ubuf = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("mesh_u"),
                size: new_cap,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.mesh_ubuf_cap = new_cap;
            self.mesh_bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("mesh_bg"),
                layout: &self.mesh_bgl,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &self.mesh_ubuf,
                        offset: 0,
                        size: wgpu::BufferSize::new(std::mem::size_of::<MeshUniforms>() as u64),
                    }),
                }],
            });
        }
        self.queue.write_buffer(&self.mesh_ubuf, 0, &mesh_bytes);

        let clear = scene.clear_color.as_deref().map(|c| parse_color_linear(c, "clearColor", diags)).unwrap_or([0.0; 4]);
        let clear_color = wgpu::Color {
            r: (clear[0] * clear[3]) as f64,
            g: (clear[1] * clear[3]) as f64,
            b: (clear[2] * clear[3]) as f64,
            a: clear[3] as f64,
        };
        let post_u = PostUniforms {
            exposure: if scene.exposure.is_finite() { scene.exposure.max(0.0) } else { 1.0 },
            mode: match scene.tone_mapping {
                ToneMapping::None => 0,
                ToneMapping::Neutral => 1,
                ToneMapping::Aces => 2,
                ToneMapping::Agx => 3,
                ToneMapping::Reinhard => 4,
            },
            bloom_strength: scene.bloom.as_ref().map(|b| b.strength.max(0.0)).unwrap_or(0.0),
            has_bg: u32::from(bg_pipeline.is_some()),
        };
        self.queue.write_buffer(&self.post_buf, 0, bytemuck::bytes_of(&post_u));

        // Shadow maps: fit each caster's projection to everything that casts or receives.
        let bounds = draws.iter().filter(|d| d.casts || d.receives).filter_map(|d| d.aabb).reduce(Aabb::union);
        let mut shadow_u = ShadowUniforms { vp: [camera::IDENTITY; MAX_SHADOW_CASTERS], params: [[0.0; 4]; MAX_SHADOW_CASTERS], count: [0; 4] };
        let active_casters = if let Some(bounds) = bounds.filter(|_| !casters.is_empty()) {
            shadow_u.count[0] = casters.len() as u32;
            for (slot, l) in casters.iter().enumerate() {
                let vp = light_view_proj(l, bounds);
                shadow_u.vp[slot] = vp;
                shadow_u.params[slot] = [l.shadow_bias, l.shadow_normal_bias, l.shadow_radius.max(0.0), 1.0 / map_size as f32];
                self.queue.write_buffer(&self.shadow_pass_bufs[slot], 0, bytemuck::bytes_of(&vp));
            }
            casters.len()
        } else {
            0
        };
        self.queue.write_buffer(&self.shadow_buf, 0, bytemuck::bytes_of(&shadow_u));
        self.queue.write_buffer(&self.env_buf, 0, bytemuck::bytes_of(&env_u));
        if let Some((_, sh)) = bg_pipeline.as_ref() {
            let su = pack_shader_uniforms(w as f32, h as f32, sh);
            self.queue.write_buffer(&self.shader_buf, 0, bytemuck::bytes_of(&su));
        }

        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("3d_encoder") });
        for slot in 0..active_casters {
            let maps = self.shadow_maps.as_ref().expect("shadow maps ensured");
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow_pass"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &maps.layer_views[slot],
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.shadow_pipeline);
            pass.set_bind_group(0, &self.shadow_pass_bgs[slot], &[]);
            for d in draws.iter().filter(|d| d.casts) {
                pass.set_bind_group(1, &self.mesh_bg, &[d.dyn_offset]);
                pass.set_vertex_buffer(0, d.vbuf.slice(..));
                pass.set_vertex_buffer(1, d.inst.as_ref().unwrap_or(&self.identity_instance).slice(..));
                pass.set_index_buffer(d.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..d.idx_count, 0, 0..d.inst_count);
            }
        }

        let t = self.targets.as_ref().expect("targets ensured");
        let shadow_bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow_bg"),
            layout: &self.shadow_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&self.shadow_maps.as_ref().expect("shadow maps").sample_view),
                },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.shadow_sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: self.shadow_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&env.specular) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&env.irradiance) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(self.ibl.lut_view()) },
                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(&self.env_sampler) },
                wgpu::BindGroupEntry { binding: 7, resource: self.env_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::TextureView(&env.base) },
            ],
        });
        if let Some((pipe, _)) = bg_pipeline.as_ref() {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("3d_bg_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &t.bg_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, &self.shader_bg, &[]);
            pass.draw(0..3, 0..1);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("3d_mesh_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &t.msaa_view,
                    depth_slice: None,
                    resolve_target: Some(&t.hdr_view),
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(clear_color), store: wgpu::StoreOp::Discard },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &t.depth_view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if let Some(p) = &env_bg_pipeline {
                pass.set_pipeline(p);
                pass.set_bind_group(0, &self.scene_bg, &[]);
                pass.set_bind_group(1, &self.mesh_bg, &[0]);
                pass.set_bind_group(2, &self.default_mat_bg, &[]);
                pass.set_bind_group(3, &shadow_bg, &[]);
                pass.draw(0..3, 0..1);
            }
            pass.set_bind_group(0, &self.scene_bg, &[]);
            pass.set_bind_group(3, &shadow_bg, &[]);
            for d in &draws {
                pass.set_pipeline(&d.pipeline);
                pass.set_bind_group(1, &self.mesh_bg, &[d.dyn_offset]);
                pass.set_bind_group(2, &d.mat_bg, &[]);
                pass.set_vertex_buffer(0, d.vbuf.slice(..));
                pass.set_vertex_buffer(1, d.inst.as_ref().unwrap_or(&self.identity_instance).slice(..));
                pass.set_index_buffer(d.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..d.idx_count, 0, 0..d.inst_count);
            }
        }
        if let Some(spec) = &scene.bloom {
            self.bloom.run(&self.device, &mut encoder, &t.hdr_view, w, h, spec);
        }
        let bloom_view = if scene.bloom.is_some() { self.bloom.output() } else { &self.bloom.black };
        let post_bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("post_bg"),
            layout: &self.post_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&t.hdr_view) },
                wgpu::BindGroupEntry { binding: 1, resource: self.post_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(bloom_view) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.bloom.sampler_for_composite) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&t.bg_view) },
            ],
        });
        {
            let post_target = out_override.unwrap_or(&t.out_view);
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("3d_post_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: post_target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.post_pipeline);
            pass.set_bind_group(0, &post_bg, &[]);
            pass.draw(0..3, 0..1);
        }

        let items: Vec<DiagItem> =
            draws.iter().filter_map(|d| d.aabb.map(|aabb| DiagItem { source: d.src.clone(), aabb, flat: d.flat })).collect();
        (encoder, cam, items)
    }

    fn ensure_shadow_maps(&mut self, size: u32) {
        if self.shadow_maps.as_ref().is_some_and(|m| m.size == size) {
            return;
        }
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow_maps"),
            size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: MAX_SHADOW_CASTERS as u32 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let layer_views = (0..MAX_SHADOW_CASTERS as u32)
            .map(|i| {
                tex.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: i,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let sample_view = tex.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        self.shadow_maps = Some(ShadowMaps { size, sample_view, layer_views });
    }

    /// Instance buffer for `m` (`None` buffer = shared identity). `None` result = nothing to draw.
    fn instance_buffer(&mut self, idx: usize, m: &Mesh3dSpec, src: &str, diags: &mut Vec<Diagnostic>) -> Option<(Option<wgpu::Buffer>, u32)> {
        if m.instances.is_empty() {
            return Some((None, 1));
        }
        if m.instances.len() > MAX_INSTANCES {
            diags.push(
                Diagnostic::warning(
                    "too_many_instances",
                    format!("{} instances exceed the {MAX_INSTANCES} limit; extra ones were dropped", m.instances.len()),
                )
                .with_source(src),
            );
        }
        let mut bad = 0usize;
        let raw: Vec<InstanceRaw> = m
            .instances
            .iter()
            .take(MAX_INSTANCES)
            .enumerate()
            .filter_map(|(i, inst)| {
                let model = mat4_trs(inst.position, inst.rotation_deg, inst.scale);
                if !camera::is_finite_m4(&model) {
                    bad += 1;
                    return None;
                }
                let c = inst
                    .color
                    .as_deref()
                    .map(|c| parse_color_linear(c, &format!("{src}.instances[{i}].color"), diags))
                    .unwrap_or([1.0; 4]);
                Some(InstanceRaw { model, normal: normal_matrix(&model), color: [c[0], c[1], c[2], 1.0] })
            })
            .collect();
        if bad > 0 {
            diags.push(
                Diagnostic::error(
                    "non_finite_value",
                    format!("{bad} instance(s) have NaN or Infinity in position/rotation/scale and were skipped"),
                )
                .with_source(src),
            );
        }
        if raw.is_empty() {
            return None;
        }
        let bytes: &[u8] = bytemuck::cast_slice(&raw);
        let mut h = std::collections::hash_map::DefaultHasher::new();
        bytes.hash(&mut h);
        let inst_hash = h.finish();
        self.misc_clock += 1;
        let tick = self.misc_clock;
        let cache_key = (idx, src.to_string());
        let count = raw.len() as u32;
        if let Some(entry) = self.instance_cache.get_mut(&cache_key) {
            if entry.hash == inst_hash && entry.count == count {
                entry.used = tick;
                return Some((Some(entry.buf.clone()), count));
            }
            if entry.cap >= bytes.len() as u64 {
                self.queue.write_buffer(&entry.buf, 0, bytes);
                entry.hash = inst_hash;
                entry.count = count;
                entry.used = tick;
                return Some((Some(entry.buf.clone()), count));
            }
        }
        if self.instance_cache.len() >= MAX_INSTANCE_CACHE
            && let Some(old) = self.instance_cache.iter().min_by_key(|(_, e)| e.used).map(|(k, _)| k.clone())
        {
            self.instance_cache.remove(&old);
        }
        let cap = (bytes.len() as u64).next_power_of_two().max(64);
        let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("instances"),
            size: cap,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue.write_buffer(&buf, 0, bytes);
        self.instance_cache.insert(
            cache_key,
            InstanceEntry { hash: inst_hash, buf: buf.clone(), cap, count, used: tick },
        );
        Some((Some(buf), count))
    }

    fn read_back(&mut self, mut encoder: wgpu::CommandEncoder, w: u32, h: u32) -> Result<Vec<u8>, RenderError> {
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let unpadded = w * 4;
        let padded = unpadded.div_ceil(align) * align;
        let need = (padded * h) as u64;
        if self.readback_buf.as_ref().is_none_or(|(_, cap)| *cap < need) {
            let cap = need.next_power_of_two();
            let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("3d_readback"),
                size: cap,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            self.readback_buf = Some((buf, cap));
        }
        let t = self.targets.as_ref().expect("targets ensured");
        let buf = &self.readback_buf.as_ref().expect("readback ensured").0;
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &t.out_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: buf,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: Some(h) },
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.queue.submit(std::iter::once(encoder.finish()));
        let slice = buf.slice(..need);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        rx.recv()
            .map_err(|e| RenderError::Message(e.to_string()))?
            .map_err(|e| RenderError::Message(format!("wgpu readback map failed: {e:?}")))?;
        let mapped = slice
            .get_mapped_range()
            .map_err(|e| RenderError::Message(format!("wgpu readback range failed: {e:?}")))?;
        let mut out = vec![0u8; (unpadded * h) as usize];
        for row in 0..h as usize {
            let s = row * padded as usize;
            out[row * unpadded as usize..(row + 1) * unpadded as usize].copy_from_slice(&mapped[s..s + unpadded as usize]);
        }
        drop(mapped);
        buf.unmap();
        Ok(out)
    }
}

fn ensure_wireframe_ib(
    device: &wgpu::Device,
    cache: &mut HashMap<u64, (wgpu::Buffer, u32, u64)>,
    clock: &mut u64,
    key: u64,
    indices: &[u32],
    prim: &str,
) -> (wgpu::Buffer, u32) {
    *clock += 1;
    let tick = *clock;
    if let Some((buf, count, used)) = cache.get_mut(&key) {
        *used = tick;
        return (buf.clone(), *count);
    }
    if cache.len() >= MAX_WIREFRAME_CACHE
        && let Some(old) = cache.iter().min_by_key(|(_, (_, _, u))| *u).map(|(k, _)| *k)
    {
        cache.remove(&old);
    }
    let li = wireframe_indices(&Geometry { vertices: Vec::new(), indices: indices.to_vec() }, prim);
    let count = li.len() as u32;
    let buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("mesh_lines"),
        contents: bytemuck::cast_slice(&li),
        usage: wgpu::BufferUsages::INDEX,
    });
    cache.insert(key, (buf.clone(), count, tick));
    (buf, count)
}

fn ensure_deformed_vb(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    cache: &mut HashMap<(u64, usize, usize), (wgpu::Buffer, u64, u64)>,
    clock: &mut u64,
    key: (u64, usize, usize),
    verts: &[Vertex3d],
) -> wgpu::Buffer {
    *clock += 1;
    let tick = *clock;
    let bytes: &[u8] = bytemuck::cast_slice(verts);
    let need = (bytes.len() as u64).max(64);
    if let Some((buf, cap, used)) = cache.get_mut(&key)
        && *cap >= need
    {
        *used = tick;
        queue.write_buffer(buf, 0, bytes);
        return buf.clone();
    }
    if cache.len() >= MAX_DEFORMED_VBS
        && let Some(old) = cache.iter().min_by_key(|(_, (_, _, u))| *u).map(|(k, _)| *k)
    {
        cache.remove(&old);
    }
    let cap = need.next_power_of_two();
    let buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("gltf_deformed_vb"),
        size: cap,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&buf, 0, bytes);
    cache.insert(key, (buf.clone(), cap, tick));
    buf
}

fn assemble_custom_wgsl(raw: &str) -> String {
    let trimmed = raw.trim();
    let math_lib = hooks::LIB_WGSL;
    if trimmed.contains("fn vs_main") && trimmed.contains("fn fs_main") {
        trimmed.to_string()
    } else if trimmed.contains("fn fs_main") {
        format!("{FULLSCREEN_WGSL_HEADER}\n{math_lib}\n{trimmed}")
    } else {
        format!("{FULLSCREEN_WGSL_HEADER}\n{math_lib}\n@fragment\nfn fs_main(in: VsOut) -> @location(0) vec4<f32> {{\n{trimmed}\n}}\n")
    }
}

fn pack_shader_uniforms(width: f32, height: f32, sh: &lightitup_protocol::Shader3dSpec) -> ShaderUniforms {
    let u = |idx: usize| sh.uniforms.get(idx).copied().unwrap_or(0.0);
    let b = |idx: usize| sh.audio_bands.get(idx).copied().unwrap_or(0.0);
    ShaderUniforms {
        resolution_time: [width, height, sh.time, width / height.max(1.0)],
        params0: [u(0), u(1), u(2), u(3)],
        params1: [u(4), u(5), u(6), u(7)],
        fft: [[b(0), b(1), b(2), b(3)], [b(4), b(5), b(6), b(7)], [b(8), b(9), b(10), b(11)], [b(12), b(13), b(14), b(15)]],
    }
}

/// Seconds since local-epoch midnight-ish (UNIX mod 86400): precise in f32 and monotone within a day.
fn hook_time() -> f32 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    (now.as_secs_f64() % 86400.0) as f32
}

fn pack_scene_uniforms(scene: &Scene3dSpec, cam: &ResolvedCamera, diags: &mut Vec<Diagnostic>) -> (SceneUniforms, Vec<lightitup_protocol::Light3dSpec>) {
    let mut ambient = [0.0f32; 3];
    if let Some(c) = scene.ambient_color.as_deref() {
        let c = parse_color_linear(c, "ambientColor", diags);
        let i = scene.ambient_intensity.max(0.0);
        ambient = [c[0] * i, c[1] * i, c[2] * i];
    } else if scene.ambient_intensity > 0.0 {
        ambient = [scene.ambient_intensity; 3];
    }
    let mut lights = [GpuLight::default(); MAX_LIGHTS];
    let mut count = 0usize;
    let mut dropped = 0usize;
    let mut casters = Vec::new();
    let mut extra_casters = 0usize;
    for (i, l) in scene.lights.iter().enumerate() {
        let src = format!("light:{i}");
        let col = parse_color_linear(&l.color, &format!("{src}.color"), diags);
        let intensity = if l.intensity.is_finite() { l.intensity.max(0.0) } else { 0.0 };
        if l.kind == LightKind::Ambient {
            for k in 0..3 {
                ambient[k] += col[k] * intensity;
            }
            continue;
        }
        if count == MAX_LIGHTS {
            dropped += 1;
            continue;
        }
        let kind = match l.kind {
            LightKind::Directional => 0.0,
            LightKind::Point => 1.0,
            LightKind::Spot => 2.0,
            _ => 3.0,
        };
        let dir = norm3(sub3(l.target, l.position));
        let angle = l.angle_deg.clamp(0.1, 89.9).to_radians();
        let mut shadow_slot = -1.0f32;
        if l.cast_shadow {
            match l.kind {
                LightKind::Directional | LightKind::Spot if casters.len() < MAX_SHADOW_CASTERS => {
                    shadow_slot = casters.len() as f32;
                    casters.push(l.clone());
                }
                LightKind::Directional | LightKind::Spot => extra_casters += 1,
                _ => diags.push(
                    Diagnostic::warning("unsupported_shadow", format!("{:?} lights can't cast shadows in v0.2.0", l.kind))
                        .with_hint("use a directional or spot light for shadows")
                        .with_source(src.clone()),
                ),
            }
        }
        let ground = l.ground_color.as_deref().map(|g| parse_color_linear(g, &format!("{src}.groundColor"), diags)).unwrap_or([0.0; 4]);
        lights[count] = GpuLight {
            pos_kind: [l.position[0], l.position[1], l.position[2], kind],
            dir_range: [dir[0], dir[1], dir[2], l.distance.max(0.0)],
            color_intensity: [col[0], col[1], col[2], intensity],
            spot_decay: [angle.cos(), (angle * (1.0 - l.penumbra.clamp(0.0, 1.0))).cos(), l.decay.max(0.0), shadow_slot],
            ground: [ground[0], ground[1], ground[2], 0.0],
        };
        count += 1;
    }
    if dropped > 0 {
        diags.push(
            Diagnostic::warning("too_many_lights", format!("{dropped} light(s) beyond the {MAX_LIGHTS}-light limit were ignored"))
                .with_hint("merge lights or use an environment for fill light"),
        );
    }
    if extra_casters > 0 {
        diags.push(
            Diagnostic::warning(
                "too_many_shadow_casters",
                format!("{extra_casters} shadow-casting light(s) beyond the {MAX_SHADOW_CASTERS}-caster limit render unshadowed"),
            )
            .with_hint("keep castShadow on the one or two lights that matter"),
        );
    }
    let mut fog_color = [0.0f32; 4];
    let mut fog_params = [0.0f32; 4];
    if let Some(f) = &scene.fog {
        let c = parse_color_linear(&f.color, "fog.color", diags);
        let mode = match (f.density, f.near, f.far) {
            (Some(d), _, _) if d.is_finite() => {
                fog_params[0] = d.max(0.0);
                2.0
            }
            (None, Some(n), Some(fr)) if n.is_finite() && fr.is_finite() && fr > n => {
                fog_params[1] = n;
                fog_params[2] = fr;
                1.0
            }
            _ => {
                diags.push(
                    Diagnostic::warning("invalid_value", "fog needs `density` (exp²) or `near` < `far` (linear); fog disabled")
                        .with_source("fog"),
                );
                0.0
            }
        };
        fog_color = [c[0], c[1], c[2], mode];
    }
    let p = cam.position;
    let su = SceneUniforms {
        view_proj: cam.view_proj,
        camera_pos: [p[0], p[1], p[2], scene.time.unwrap_or_else(hook_time)],
        ambient: [ambient[0], ambient[1], ambient[2], 0.0],
        counts: [count as u32, 0, 0, 0],
        fog_color,
        fog_params,
        lights,
    };
    (su, casters)
}

fn pack_mesh_uniforms(m: &Mesh3dSpec, model: &camera::M4, src: &str, diags: &mut Vec<Diagnostic>) -> MeshUniforms {
    let n = normal_matrix(model);
    let col = parse_color_linear(&m.color, &format!("{src}.color"), diags);
    let em = m.emissive.as_deref().map(|e| parse_color_linear(e, &format!("{src}.emissive"), diags)).unwrap_or([0.0; 4]);
    let ei = m.emissive_intensity.max(0.0);
    let mut params = [[0.0f32; 4]; 4];
    for (i, v) in m.uniforms.iter().take(16).enumerate() {
        params[i / 4][i % 4] = *v;
    }
    MeshUniforms {
        model: *model,
        normal_c0: n[0],
        normal_c1: n[1],
        normal_c2: n[2],
        base_color: [col[0], col[1], col[2], (col[3] * m.opacity).clamp(0.0, 1.0)],
        emissive: [em[0] * ei, em[1] * ei, em[2] * ei, 0.0],
        material: [m.metalness.clamp(0.0, 1.0), m.roughness.clamp(0.0, 1.0), m.normal_scale, 0.0],
        extra: [0.0; 4],
        params,
    }
}

/// glTF part material (already linear); mesh `opacity` and hook `uniforms` still apply.
fn pack_model_uniforms(mm: &ModelMaterial, model: &camera::M4, m: &Mesh3dSpec) -> MeshUniforms {
    let n = normal_matrix(model);
    let mut params = [[0.0f32; 4]; 4];
    for (i, v) in m.uniforms.iter().take(16).enumerate() {
        params[i / 4][i % 4] = *v;
    }
    let b = mm.base_color;
    MeshUniforms {
        model: *model,
        normal_c0: n[0],
        normal_c1: n[1],
        normal_c2: n[2],
        base_color: [b[0], b[1], b[2], (b[3] * m.opacity).clamp(0.0, 1.0)],
        emissive: [mm.emissive[0], mm.emissive[1], mm.emissive[2], 0.0],
        material: [mm.metalness.clamp(0.0, 1.0), mm.roughness.clamp(0.0, 1.0), mm.normal_scale, 0.0],
        extra: [0.0; 4],
        params,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lightitup_protocol::{Camera3dSpec, Light3dSpec, LightKind, Shader3dSpec, ToneMapping};

    /// GPU tests skip (pass) on machines without a DX12 adapter.
    pub(crate) fn gpu() -> Option<Wgpu3dRenderer> {
        if !probe_3d_gpu().available {
            eprintln!("skipping: no DX12 adapter");
            return None;
        }
        Some(Wgpu3dRenderer::new().expect("wgpu 3d renderer"))
    }

    pub(crate) fn px(bgra: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * w + x) * 4) as usize;
        [bgra[i], bgra[i + 1], bgra[i + 2], bgra[i + 3]]
    }

    /// Diagnostics a test fixture should not produce. Bright test fixtures (tone mapping off,
    /// white emissive) legitimately trigger the factual `frame_blown_out` warning, so it is ignored.
    pub(crate) fn noisy(d: &[lightitup_protocol::Diagnostic]) -> Vec<&lightitup_protocol::Diagnostic> {
        d.iter().filter(|d| d.code != "frame_blown_out").collect()
    }

    pub(crate) fn srgb_byte_to_linear(b: u8) -> f32 {
        let c = b as f32 / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    }

    fn cam(z: f32) -> Camera3dSpec {
        Camera3dSpec { position: [0.0, 0.0, z], fov_deg: 40.0, ..Default::default() }
    }

    fn head_light(intensity: f32) -> Light3dSpec {
        Light3dSpec { kind: LightKind::Directional, position: [0.0, 0.0, 3.0], intensity, ..Default::default() }
    }

    fn sphere(color: &str) -> Mesh3dSpec {
        Mesh3dSpec { primitive: "sphere".into(), color: color.into(), radius: Some(1.0), segments: Some(96), ..Default::default() }
    }

    #[test]
    fn matte_sphere_has_no_specular_hotspot() {
        let Some(mut r) = gpu() else { return };
        let scene = Scene3dSpec {
            camera: cam(3.0),
            lights: vec![head_light(3.0)],
            meshes: vec![sphere("#808080")],
            tone_mapping: ToneMapping::None,
            ..Default::default()
        };
        let out = r.render_scene(&scene, 128, 128).unwrap();
        assert!(noisy(&out.diagnostics).is_empty(), "{:?}", out.diagnostics);
        let c = px(&out.bgra, 128, 64, 64);
        // Lambert: lin(#80)=0.216 × 3/π = 0.206, + GGX(F0 0.04, rough 1) ≈ 0.0095 → sRGB ≈ 127.
        assert!((c[2] as i32 - 127).abs() <= 6, "center {c:?}");
        let brightest = out.bgra.chunks_exact(4).map(|p| p[2]).max().unwrap();
        assert!(brightest as i32 - c[2] as i32 <= 3, "hotspot: brightest {brightest} vs center {}", c[2]);
    }

    #[test]
    fn no_lights_renders_black_not_hidden_fill() {
        let Some(mut r) = gpu() else { return };
        let scene = Scene3dSpec { camera: cam(3.0), meshes: vec![sphere("#ffffff")], ..Default::default() };
        let out = r.render_scene(&scene, 64, 64).unwrap();
        let opaque: Vec<_> = out.bgra.chunks_exact(4).filter(|p| p[3] > 200).collect();
        assert!(!opaque.is_empty(), "sphere should still cover pixels");
        assert!(opaque.iter().all(|p| p[0] <= 2 && p[1] <= 2 && p[2] <= 2), "found lit pixels without lights");
    }

    #[test]
    fn point_light_follows_inverse_square() {
        let Some(mut r) = gpu() else { return };
        let center = |r: &mut Wgpu3dRenderer, d: f32| {
            let scene = Scene3dSpec {
                camera: cam(5.0),
                lights: vec![Light3dSpec { kind: LightKind::Point, position: [0.0, 0.0, d], intensity: 2.5, ..Default::default() }],
                meshes: vec![Mesh3dSpec { primitive: "plane".into(), width: Some(4.0), height: Some(4.0), ..Default::default() }],
                tone_mapping: ToneMapping::None,
                ..Default::default()
            };
            let out = r.render_scene(&scene, 64, 64).unwrap();
            srgb_byte_to_linear(px(&out.bgra, 64, 32, 32)[2])
        };
        let (near, far) = (center(&mut r, 1.0), center(&mut r, 2.0));
        let ratio = near / far;
        assert!((ratio - 4.0).abs() < 0.4, "near {near} far {far} ratio {ratio}");
    }

    #[test]
    fn transparent_background_is_premultiplied() {
        let Some(mut r) = gpu() else { return };
        let scene = Scene3dSpec {
            camera: cam(3.0),
            lights: vec![head_light(3.0)],
            meshes: vec![Mesh3dSpec { opacity: 0.5, ..sphere("#ff8040") }],
            ..Default::default()
        };
        let out = r.render_scene(&scene, 64, 64).unwrap();
        assert_eq!(px(&out.bgra, 64, 0, 0)[3], 0, "corner should be transparent");
        let semi = px(&out.bgra, 64, 32, 32);
        assert!((100..=155).contains(&semi[3]), "opacity 0.5 center alpha {semi:?}");
        assert!(out.bgra.chunks_exact(4).all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]));
    }

    #[test]
    fn tone_mapping_modes_all_compile_and_differ_for_hdr_input() {
        let Some(mut r) = gpu() else { return };
        let mut seen = Vec::new();
        for tm in [ToneMapping::None, ToneMapping::Neutral, ToneMapping::Aces, ToneMapping::Agx, ToneMapping::Reinhard] {
            let scene = Scene3dSpec {
                camera: cam(3.0),
                meshes: vec![Mesh3dSpec { emissive: Some("#808080".into()), emissive_intensity: 2.0, ..sphere("#000000") }],
                tone_mapping: tm,
                ..Default::default()
            };
            let out = r.render_scene(&scene, 32, 32).unwrap();
            let c = px(&out.bgra, 32, 16, 16)[2];
            if tm == ToneMapping::None {
                // 0.216 × 2 = 0.43 linear → sRGB ≈ 175, no curve applied.
                assert!((c as i32 - 175).abs() <= 4, "None should pass linear values through: {c}");
            }
            // Distinctness on a saturated HDR color (gray can coincide between curves).
            let hot = Scene3dSpec {
                meshes: vec![Mesh3dSpec { emissive: Some("#ff8040".into()), emissive_intensity: 3.0, ..sphere("#000000") }],
                ..scene
            };
            let p = px(&r.render_scene(&hot, 32, 32).unwrap().bgra, 32, 16, 16);
            seen.push((p[2], p[1], p[0]));
        }
        let mut uniq = seen.clone();
        uniq.sort_unstable();
        uniq.dedup();
        assert_eq!(uniq.len(), 5, "each operator should produce a distinct value: {seen:?}");
    }

    #[test]
    fn invalid_color_is_diagnosed() {
        let Some(mut r) = gpu() else { return };
        let scene = Scene3dSpec { camera: cam(3.0), lights: vec![head_light(3.0)], meshes: vec![sphere("#zzz")], ..Default::default() };
        let out = r.render_scene(&scene, 32, 32).unwrap();
        assert!(out.diagnostics.iter().any(|d| d.code == "invalid_color" && d.source.as_deref() == Some("mesh:0.color")));
    }

    #[test]
    fn too_many_lights_warns() {
        let Some(mut r) = gpu() else { return };
        let scene = Scene3dSpec { lights: vec![head_light(0.1); 9], meshes: vec![sphere("#ffffff")], ..Default::default() };
        let out = r.render_scene(&scene, 16, 16).unwrap();
        assert!(out.diagnostics.iter().any(|d| d.code == "too_many_lights"));
    }

    #[test]
    fn fullscreen_shader_background_and_bad_wgsl_is_a_diagnostic() {
        let Some(mut r) = gpu() else { return };
        let sh_scene = Scene3dSpec {
            shader: Some(Shader3dSpec { wgsl: "return vec4<f32>(0.5, 0.5, 0.5, 1.0);".into(), ..Default::default() }),
            tone_mapping: ToneMapping::None,
            ..Default::default()
        };
        let out = r.render_scene(&sh_scene, 16, 16).unwrap();
        // Shader output is display (sRGB) color: 0.5 → byte ≈ 128 after the linear round trip.
        let c = px(&out.bgra, 16, 8, 8);
        assert!((c[2] as i32 - 128).abs() <= 2 && c[3] == 255, "{c:?}");

        let bad = Scene3dSpec {
            shader: Some(Shader3dSpec { wgsl: "not valid wgsl syntax @@@".into(), ..Default::default() }),
            ..Default::default()
        };
        let out = r.render_scene(&bad, 16, 16).expect("bad WGSL must not fail the frame");
        let d = out.diagnostics.iter().find(|d| d.code == "wgsl_compile_error").expect("diagnostic");
        assert_eq!(d.source.as_deref(), Some("shader"));
    }

    #[test]
    fn shader_background_bypasses_tone_mapping() {
        let Some(mut r) = gpu() else { return };
        // Default tone mapping (neutral) must not touch the display-referred <shader> layer.
        let s = Scene3dSpec {
            shader: Some(Shader3dSpec { wgsl: "return vec4<f32>(0.1, 0.2, 0.3, 0.9);".into(), ..Default::default() }),
            ..Default::default()
        };
        let c = px(&r.render_scene(&s, 8, 8).unwrap().bgra, 8, 4, 4);
        // Premultiplied BGRA: 0.1·0.9·255 ≈ 23, 0.2·0.9·255 ≈ 46, 0.3·0.9·255 ≈ 69, a ≈ 230.
        assert!((c[2] as i32 - 23).abs() <= 2 && (c[1] as i32 - 46).abs() <= 2 && (c[0] as i32 - 69).abs() <= 2 && (c[3] as i32 - 230).abs() <= 2, "{c:?}");
    }

    #[test]
    fn stats_count_triangles_and_draws() {
        let Some(mut r) = gpu() else { return };
        let scene = Scene3dSpec {
            lights: vec![head_light(1.0)],
            meshes: vec![Mesh3dSpec { primitive: "box".into(), ..Default::default() }; 2],
            ..Default::default()
        };
        let out = r.render_scene(&scene, 16, 16).unwrap();
        assert_eq!(out.stats.draw_calls, 2);
        assert_eq!(out.stats.triangles, 24);
    }

    fn flat_scene(meshes: Vec<Mesh3dSpec>) -> Scene3dSpec {
        Scene3dSpec {
            camera: Camera3dSpec { position: [0.0, 0.0, 8.0], fov_deg: 40.0, ..Default::default() },
            ambient_intensity: std::f32::consts::PI,
            meshes,
            tone_mapping: ToneMapping::None,
            ..Default::default()
        }
    }

    fn lit_columns(bgra: &[u8], w: u32, h: u32) -> Vec<u32> {
        let row = h / 2;
        (0..w).filter(|&x| px(bgra, w, x, row)[3] > 128).collect()
    }

    #[test]
    fn group_transform_composes() {
        let Some(mut r) = gpu() else { return };
        let nested = Mesh3dSpec {
            position: [1.0, 0.0, 0.0],
            parents: vec![lightitup_protocol::Transform3dSpec { position: [1.0, 0.0, 0.0], ..Default::default() }],
            ..Default::default()
        };
        let lone = Mesh3dSpec { position: [2.0, 0.0, 0.0], ..Default::default() };
        let a = r.render_scene(&flat_scene(vec![nested]), 64, 64).unwrap();
        let b = r.render_scene(&flat_scene(vec![lone]), 64, 64).unwrap();
        assert!(!lit_columns(&a.bgra, 64, 64).is_empty());
        assert_eq!(lit_columns(&a.bgra, 64, 64), lit_columns(&b.bgra, 64, 64));
    }

    #[test]
    fn instances_draw_n_copies() {
        let Some(mut r) = gpu() else { return };
        let inst = |x: f32| lightitup_protocol::Instance3dSpec { position: [x, 0.0, 0.0], ..Default::default() };
        let m = Mesh3dSpec { scale: [0.5; 3], instances: vec![inst(-2.0), inst(0.0), inst(2.0)], ..Default::default() };
        let out = r.render_scene(&flat_scene(vec![m]), 96, 48).unwrap();
        let cols = lit_columns(&out.bgra, 96, 48);
        let blobs = cols.windows(2).filter(|w| w[1] != w[0] + 1).count() + usize::from(!cols.is_empty());
        assert_eq!(blobs, 3, "columns {cols:?}");
        assert_eq!(out.stats.triangles, 36);
    }

    #[test]
    fn instance_color_tints_albedo() {
        let Some(mut r) = gpu() else { return };
        let m = Mesh3dSpec {
            instances: vec![lightitup_protocol::Instance3dSpec { color: Some("#ff0000".into()), ..Default::default() }],
            ..Default::default()
        };
        let out = r.render_scene(&flat_scene(vec![m]), 32, 32).unwrap();
        let c = px(&out.bgra, 32, 16, 16);
        assert!(c[2] > 200 && c[1] < 20 && c[0] < 20, "{c:?}");
    }

    #[test]
    fn too_many_instances_truncates_with_warning() {
        let Some(mut r) = gpu() else { return };
        let m = Mesh3dSpec { instances: vec![Default::default(); 16_385], ..Default::default() };
        let out = r.render_scene(&flat_scene(vec![m]), 8, 8).unwrap();
        assert!(out.diagnostics.iter().any(|d| d.code == "too_many_instances"));
        assert_eq!(out.stats.triangles, 12 * 16_384);
    }

    #[test]
    fn nan_transform_skips_mesh_with_error() {
        let Some(mut r) = gpu() else { return };
        let bad = Mesh3dSpec { key: Some("bad".into()), position: [f32::NAN, 0.0, 0.0], ..Default::default() };
        let bad_inst = Mesh3dSpec {
            instances: vec![lightitup_protocol::Instance3dSpec { scale: [f32::INFINITY; 3], ..Default::default() }],
            ..Default::default()
        };
        let out = r.render_scene(&flat_scene(vec![bad, bad_inst]), 16, 16).unwrap();
        let errs: Vec<_> = out.diagnostics.iter().filter(|d| d.code == "non_finite_value").collect();
        assert_eq!(errs.len(), 2, "{:?}", out.diagnostics);
        assert_eq!(errs[0].source.as_deref(), Some("mesh:bad"));
        assert_eq!(out.stats.draw_calls, 0);
    }

    fn working_set_bytes() -> u64 {
        use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
        use windows::Win32::System::Threading::GetCurrentProcess;
        let mut pmc = PROCESS_MEMORY_COUNTERS { cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32, ..Default::default() };
        // SAFETY: read-only counters for the current process.
        unsafe {
            if GetProcessMemoryInfo(GetCurrentProcess(), &mut pmc, pmc.cb).is_ok() { pmc.WorkingSetSize as u64 } else { 0 }
        }
    }

    const SKY_A: &str = "fn sky(d: vec3f) -> vec3f { return mix(vec3f(0.1, 0.1, 0.12), vec3f(0.5, 0.6, 0.8), d.y * 0.5 + 0.5); }";
    const SKY_B: &str = "fn sky(d: vec3f) -> vec3f { return vec3f(0.3) + vec3f(4.0) * pow(max(d.y, 0.0), 64.0); }";

    fn busy_scene(sky: &str, tex: Option<String>, model: Option<String>) -> Scene3dSpec {
        let mut meshes: Vec<Mesh3dSpec> = (0..20)
            .map(|i| Mesh3dSpec {
                primitive: ["sphere", "box", "torus", "cylinder"][i % 4].into(),
                position: [(i % 5) as f32 - 2.0, 0.5, (i / 5) as f32 - 2.0],
                scale: [0.6; 3],
                roughness: 0.4,
                metalness: (i % 2) as f32,
                cast_shadow: true,
                receive_shadow: true,
                map: tex.clone(),
                ..Default::default()
            })
            .collect();
        meshes.push(Mesh3dSpec { primitive: "plane".into(), rotation_deg: [-90.0, 0.0, 0.0], width: Some(10.0), height: Some(10.0), receive_shadow: true, ..Default::default() });
        if let Some(m) = model {
            meshes.push(Mesh3dSpec { primitive: "model".into(), model: Some(m), ..Default::default() });
        }
        Scene3dSpec {
            camera: Camera3dSpec { position: [5.0, 4.0, 6.0], ..Default::default() },
            lights: vec![Light3dSpec { position: [4.0, 6.0, 2.0], intensity: 3.0, cast_shadow: true, ..Default::default() }],
            environment: Some(lightitup_protocol::Environment3dSpec { wgsl: Some(sky.into()), ..Default::default() }),
            bloom: Some(Default::default()),
            meshes,
            ..Default::default()
        }
    }

    /// Run alone: `cargo test -p lightitup-render soak_test_repeated_3d -- --ignored`
    /// (process working set is shared with any test running in parallel).
    #[test]
    #[ignore]
    fn soak_test_repeated_3d_renders_stay_flat() {
        let Some(mut r) = gpu() else { return };
        let texs: Vec<String> = (0..8u8)
            .map(|i| super::textures::tests::write_png(&format!("soak{i}.png"), 64, 64, &vec![i * 30; 64 * 64 * 4]).to_string_lossy().into_owned())
            .collect();
        let dir = super::gltf_load::tests::assets_dir("soak");
        let (doc, bin) = super::gltf_load::tests::triangle_gltf(serde_json::json!({}), None);
        let glb = dir.join("soak.glb");
        std::fs::write(&glb, super::gltf_load::tests::glb(&doc, &bin)).unwrap();
        let glb = glb.to_string_lossy().into_owned();
        let mut at_50 = 0;
        for i in 0..300usize {
            let sky = if i % 2 == 0 { SKY_A } else { SKY_B };
            let out = r.render_scene(&busy_scene(sky, Some(texs[i % 8].clone()), Some(glb.clone())), 440, 240).unwrap();
            assert!(out.diagnostics.iter().all(|d| d.severity != lightitup_protocol::Severity::Error), "{:?}", out.diagnostics);
            if i == 50 {
                at_50 = working_set_bytes();
            }
        }
        let at_300 = working_set_bytes();
        assert!(at_300 <= at_50 + 24 * 1024 * 1024, "working set grew {} MB between render 50 and 300", (at_300 as i64 - at_50 as i64) / 1_048_576);
    }

    /// Release-only budget: `cargo test -p lightitup-render --release perf_ -- --ignored --test-threads=1`
    #[test]
    #[ignore]
    fn perf_static_frame_budget() {
        let Some(mut r) = gpu() else { return };
        let scene = busy_scene(SKY_A, None, None);
        for _ in 0..3 {
            r.render_scene(&scene, 440, 240).unwrap();
        }
        let mut ms: Vec<f64> = (0..30).map(|_| r.render_scene(&scene, 440, 240).unwrap().stats.render3d_ms).collect();
        ms.sort_by(f64::total_cmp);
        let median = ms[15];
        // A brand-new environment (sky hook compile + cubemap + prefilter) on a warm renderer.
        let cold = r.render_scene(&busy_scene(SKY_B, None, None), 440, 240).unwrap().stats.render3d_ms;
        eprintln!("median static frame {median:.2} ms, new environment frame {cold:.1} ms");
        assert!(median <= 8.0, "median static frame {median:.2} ms > 8 ms");
        assert!(cold - median <= 150.0, "new environment costs {:.1} ms > 150 ms", cold - median);
    }

    #[test]
    fn pooled_buffers_resize_and_reuse_cleanly() {
        let Some(mut r) = gpu() else { return };
        let mut s = Scene3dSpec {
            lights: vec![Light3dSpec { intensity: 3.0, ..Default::default() }],
            meshes: vec![Mesh3dSpec {
                primitive: "box".into(),
                color: "#7aa2f7".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let a = r.render_scene(&s, 64, 64).unwrap();
        assert!(noisy(&a.diagnostics).is_empty(), "{:?}", a.diagnostics);

        // Grow mesh count past initial 32-slot mesh_ubuf capacity + add instances.
        s.meshes = (0..40)
            .map(|i| Mesh3dSpec {
                primitive: "box".into(),
                position: [(i as f32 - 20.0) * 0.1, 0.0, 0.0],
                scale: [0.2; 3],
                color: "#f7768e".into(),
                instances: if i == 0 {
                    vec![
                        lightitup_protocol::Instance3dSpec { position: [0.0, 0.2, 0.0], ..Default::default() },
                        lightitup_protocol::Instance3dSpec { position: [0.0, -0.2, 0.0], ..Default::default() },
                    ]
                } else {
                    Vec::new()
                },
                ..Default::default()
            })
            .collect();
        let b = r.render_scene(&s, 240, 160).unwrap();
        assert!(noisy(&b.diagnostics).is_empty(), "{:?}", b.diagnostics);
        assert_eq!(b.bgra.len(), 240 * 160 * 4);
        assert_eq!(b.stats.draw_calls, 40);

        // Reuse grown pooled buffers again.
        let c = r.render_scene(&s, 240, 160).unwrap();
        assert_eq!(c.bgra.len(), 240 * 160 * 4);
    }
}
