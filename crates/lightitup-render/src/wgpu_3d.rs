//! Lazy hardware-accelerated `wgpu` DX12 3D & custom WGSL shader renderer with 4x MSAA,
//! procedural PBR-inspired mesh primitives, wireframe mode, and validation-scoped error reporting.

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

use bytemuck::{Pod, Zeroable};
use lightitup_protocol::{Camera3dSpec, Mesh3dSpec, Scene3dSpec};
use serde::{Deserialize, Serialize};
use wgpu::util::DeviceExt;

use crate::RenderError;
use crate::color::{Rgba, parse_color};

pub const SUPPORTED_3D_PRIMITIVES: &[&str] = &[
    "cube",
    "box",
    "sphere",
    "icosphere",
    "torus",
    "cylinder",
    "cone",
    "octahedron",
    "plane",
    "ring",
];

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

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct Vertex3d {
    position: [f32; 3],
    normal: [f32; 3],
    color: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct SceneUniforms {
    view_proj: [[f32; 4]; 4],
    camera_pos: [f32; 4],
    ambient: [f32; 4],
    light_dirs: [[f32; 4]; 4],
    light_colors: [[f32; 4]; 4],
    counts: [u32; 4],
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
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct ShaderUniforms {
    resolution_time: [f32; 4],
    params0: [f32; 4],
    params1: [f32; 4],
    fft: [[f32; 4]; 4],
}

const MSAA_SAMPLES: u32 = 4;
const TARGET_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const MAX_CACHED_SHADERS: usize = 16;

const MESH_WGSL: &str = r#"
struct SceneUniforms {
    view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    ambient: vec4<f32>,
    light_dirs: array<vec4<f32>, 4>,
    light_colors: array<vec4<f32>, 4>,
    counts: vec4<u32>,
};

struct MeshUniforms {
    model: mat4x4<f32>,
    normal_c0: vec4<f32>,
    normal_c1: vec4<f32>,
    normal_c2: vec4<f32>,
    base_color: vec4<f32>,
    emissive: vec4<f32>,
    material: vec4<f32>,
};

@group(0) @binding(0) var<uniform> scene: SceneUniforms;
@group(1) @binding(0) var<uniform> mesh: MeshUniforms;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) norm: vec3<f32>,
    @location(2) vcol: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_norm: vec3<f32>,
    @location(2) color: vec4<f32>,
};

@vertex
fn vs_main(in: VsIn) -> VsOut {
    var out: VsOut;
    let wp = mesh.model * vec4<f32>(in.pos, 1.0);
    let nmat = mat3x3<f32>(mesh.normal_c0.xyz, mesh.normal_c1.xyz, mesh.normal_c2.xyz);
    out.clip_pos = scene.view_proj * wp;
    out.world_pos = wp.xyz;
    out.world_norm = normalize(nmat * in.norm);
    out.color = in.vcol * mesh.base_color;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let n = normalize(in.world_norm);
    let v = normalize(scene.camera_pos.xyz - in.world_pos);
    let metallic = clamp(mesh.material.x, 0.0, 1.0);
    let roughness = clamp(mesh.material.y, 0.04, 1.0);
    let shininess = mix(96.0, 8.0, roughness * roughness);
    let spec_strength = mix(0.28, 1.15, metallic);
    let albedo = in.color.rgb;
    let alpha = clamp(in.color.a, 0.0, 1.0);

    let hemi = clamp(n.y * 0.5 + 0.5, 0.0, 1.0);
    var lit = albedo * scene.ambient.rgb * scene.ambient.a * mix(0.6, 1.25, hemi);

    let n_lights = min(scene.counts.x, 4u);
    for (var i = 0u; i < n_lights; i = i + 1u) {
        let lp = scene.light_dirs[i];
        let lc = scene.light_colors[i];
        var l = vec3<f32>(0.0, 1.0, 0.0);
        var atten = lc.a;
        if (lp.w > 0.5) {
            let delta = lp.xyz - in.world_pos;
            let dist = max(length(delta), 0.001);
            l = delta / dist;
            atten = lc.a / (1.0 + 0.08 * dist * dist);
        } else {
            l = normalize(lp.xyz);
        }
        let ndl = max(dot(n, l), 0.0);
        let h = normalize(l + v);
        let ndh = max(dot(n, h), 0.0);
        let spec = pow(ndh, shininess) * spec_strength;
        let diff_tint = mix(albedo, albedo * 0.45, metallic);
        let spec_tint = mix(vec3<f32>(1.0), albedo, metallic);
        lit = lit + (diff_tint * ndl + spec_tint * spec) * lc.rgb * atten;
    }

    let fresnel = pow(1.0 - max(dot(n, v), 0.0), 3.0);
    lit = lit + mix(vec3<f32>(0.22), albedo, 0.65) * fresnel * (0.14 + 0.25 * metallic);
    lit = lit + mesh.emissive.rgb * mesh.emissive.a;

    // Reinhard tone mapping keeps highlights smooth without harsh clipping.
    lit = lit / (vec3<f32>(1.0) + lit * 0.22);
    return vec4<f32>(clamp(lit, vec3<f32>(0.0), vec3<f32>(1.0)), alpha);
}
"#;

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

/// Probes DX12 `wgpu` GPU availability without instantiating persistent render targets.
pub fn probe_3d_gpu() -> Wgpu3dInfo {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::DX12,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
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
    });

    match adapter {
        Ok(adp) => {
            let info = adp.get_info();
            let features = vec![
                "msaa-4x".into(),
                "depth32float".into(),
                "wgsl-custom-shader".into(),
                "wireframe".into(),
                "premultiplied-alpha".into(),
            ];
            Wgpu3dInfo {
                available: true,
                adapter_name: Some(info.name),
                backend: format!("{:?}", info.backend),
                features,
                primitives: SUPPORTED_3D_PRIMITIVES.iter().map(|s| (*s).to_string()).collect(),
                error: None,
            }
        }
        Err(err) => Wgpu3dInfo {
            available: false,
            adapter_name: None,
            backend: "dx12".into(),
            features: Vec::new(),
            primitives: SUPPORTED_3D_PRIMITIVES.iter().map(|s| (*s).to_string()).collect(),
            error: Some(format!("{err}")),
        },
    }
}

/// Hardware-accelerated lazy `wgpu` DX12 3D & custom WGSL renderer.
pub struct Wgpu3dRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    scene_bgl: wgpu::BindGroupLayout,
    mesh_bgl: wgpu::BindGroupLayout,
    shader_bgl: wgpu::BindGroupLayout,
    solid_pipeline: wgpu::RenderPipeline,
    wire_pipeline: wgpu::RenderPipeline,
    shader_cache: HashMap<u64, wgpu::RenderPipeline>,
    uniform_stride: u64,
}

impl Wgpu3dRenderer {
    pub fn new() -> Result<Self, RenderError> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::DX12,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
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

        let scene_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene_bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let mesh_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mesh_bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(mesh_size),
                },
                count: None,
            }],
        });

        let shader_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shader_bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let mesh_sm = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("mesh_wgsl"),
            source: wgpu::ShaderSource::Wgsl(MESH_WGSL.into()),
        });
        let mesh_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("mesh_pl"),
            bind_group_layouts: &[Some(&scene_bgl), Some(&mesh_bgl)],
            immediate_size: 0,
        });

        let vertex_layouts = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex3d>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: 12,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: 24,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x4,
                },
            ],
        })];

        let solid_pipeline = Self::create_mesh_pipeline(
            &device,
            &mesh_pl,
            &mesh_sm,
            &vertex_layouts,
            wgpu::PrimitiveTopology::TriangleList,
            Some(wgpu::Face::Back),
        );
        let wire_pipeline = Self::create_mesh_pipeline(
            &device,
            &mesh_pl,
            &mesh_sm,
            &vertex_layouts,
            wgpu::PrimitiveTopology::LineList,
            None,
        );

        Ok(Self {
            device,
            queue,
            scene_bgl,
            mesh_bgl,
            shader_bgl,
            solid_pipeline,
            wire_pipeline,
            shader_cache: HashMap::new(),
            uniform_stride,
        })
    }

    fn create_mesh_pipeline(
        device: &wgpu::Device,
        layout: &wgpu::PipelineLayout,
        module: &wgpu::ShaderModule,
        vertex_layouts: &[Option<wgpu::VertexBufferLayout<'_>>],
        topology: wgpu::PrimitiveTopology,
        cull_mode: Option<wgpu::Face>,
    ) -> wgpu::RenderPipeline {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("lightitup_mesh_pipeline"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("vs_main"),
                buffers: vertex_layouts,
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: TARGET_FORMAT,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: MSAA_SAMPLES,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview_mask: None,
            cache: None,
        })
    }

    fn get_or_compile_shader(&mut self, wgsl: &str) -> Result<wgpu::RenderPipeline, RenderError> {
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
        let pl = self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("custom_wgsl_pl"),
            bind_group_layouts: &[Some(&self.shader_bgl)],
            immediate_size: 0,
        });
        let pipeline = self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("custom_wgsl_pipeline"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: TARGET_FORMAT,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: MSAA_SAMPLES,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview_mask: None,
            cache: None,
        });

        if let Some(err) = pollster::block_on(scope.pop()) {
            return Err(RenderError::Message(format!("WGSL shader error: {err}")));
        }

        if self.shader_cache.len() >= MAX_CACHED_SHADERS {
            self.shader_cache.clear();
        }
        self.shader_cache.insert(key, pipeline.clone());
        Ok(pipeline)
    }

    /// Renders `scene` via hardware `wgpu` DX12 and returns premultiplied `BGRA8` pixels.
    pub fn render_scene_bgra(
        &mut self,
        scene: &Scene3dSpec,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, RenderError> {
        let w = width.clamp(1, 4096);
        let h = height.clamp(1, 4096);

        let custom_pipeline = match &scene.shader {
            Some(sh) if !sh.wgsl.trim().is_empty() => Some(self.get_or_compile_shader(&sh.wgsl)?),
            _ => None,
        };

        let msaa_tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("3d_msaa"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: MSAA_SAMPLES,
            dimension: wgpu::TextureDimension::D2,
            format: TARGET_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let resolve_tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("3d_resolve"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: TARGET_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let depth_tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("3d_depth"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: MSAA_SAMPLES,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });

        let msaa_view = msaa_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let resolve_view = resolve_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let depth_view = depth_tex.create_view(&wgpu::TextureViewDescriptor::default());

        let clear = scene
            .clear_color
            .as_deref()
            .and_then(parse_color)
            .unwrap_or(Rgba::TRANSPARENT);
        let clear_color = wgpu::Color {
            r: (clear.r * clear.a) as f64,
            g: (clear.g * clear.a) as f64,
            b: (clear.b * clear.a) as f64,
            a: clear.a as f64,
        };

        let shader_bg = custom_pipeline.as_ref().map(|_| {
            let sh = scene.shader.as_ref().unwrap();
            let su = pack_shader_uniforms(w as f32, h as f32, sh);
            let buf = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("shader_u"),
                contents: bytemuck::bytes_of(&su),
                usage: wgpu::BufferUsages::UNIFORM,
            });
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("shader_bg"),
                layout: &self.shader_bgl,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buf.as_entire_binding(),
                }],
            })
        });

        struct PreparedDraw {
            vbuf: wgpu::Buffer,
            ibuf: wgpu::Buffer,
            idx_count: u32,
            wireframe: bool,
            dyn_offset: u32,
        }

        let scene_uniforms = pack_scene_uniforms(scene, w as f32 / h as f32);
        let scene_buf = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("scene_u"),
            contents: bytemuck::bytes_of(&scene_uniforms),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let scene_bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene_bg"),
            layout: &self.scene_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: scene_buf.as_entire_binding(),
            }],
        });

        let mut draws: Vec<PreparedDraw> = Vec::with_capacity(scene.meshes.len());
        let mut mesh_uniform_bytes =
            vec![0u8; (scene.meshes.len().max(1) as u64 * self.uniform_stride) as usize];
        for (idx, m) in scene.meshes.iter().enumerate() {
            let (verts, indices) = build_primitive_geometry(&m.primitive, m.segments, m.wireframe);
            if indices.is_empty() {
                continue;
            }
            let mu = pack_mesh_uniforms(m);
            let offset = (idx as u64 * self.uniform_stride) as usize;
            let raw = bytemuck::bytes_of(&mu);
            mesh_uniform_bytes[offset..offset + raw.len()].copy_from_slice(raw);

            let vbuf = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("mesh_vb"),
                contents: bytemuck::cast_slice(&verts),
                usage: wgpu::BufferUsages::VERTEX,
            });
            let ibuf = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("mesh_ib"),
                contents: bytemuck::cast_slice(&indices),
                usage: wgpu::BufferUsages::INDEX,
            });
            draws.push(PreparedDraw {
                vbuf,
                ibuf,
                idx_count: indices.len() as u32,
                wireframe: m.wireframe,
                dyn_offset: offset as u32,
            });
        }

        let mesh_ubuf = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("mesh_u"),
            contents: &mesh_uniform_bytes,
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let mesh_bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("mesh_bg"),
            layout: &self.mesh_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &mesh_ubuf,
                    offset: 0,
                    size: wgpu::BufferSize::new(std::mem::size_of::<MeshUniforms>() as u64),
                }),
            }],
        });

        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let unpadded_bpr = w * 4;
        let padded_bpr = unpadded_bpr.div_ceil(align) * align;
        let readback_buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("3d_readback"),
            size: (padded_bpr * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("3d_encoder"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("3d_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &msaa_view,
                    depth_slice: None,
                    resolve_target: Some(&resolve_view),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear_color),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            if let (Some(pipe), Some(bg)) = (&custom_pipeline, &shader_bg) {
                pass.set_pipeline(pipe);
                pass.set_bind_group(0, bg, &[]);
                pass.draw(0..3, 0..1);
            }

            if !draws.is_empty() {
                pass.set_bind_group(0, &scene_bg, &[]);
                for draw in &draws {
                    pass.set_pipeline(if draw.wireframe {
                        &self.wire_pipeline
                    } else {
                        &self.solid_pipeline
                    });
                    pass.set_bind_group(1, &mesh_bg, &[draw.dyn_offset]);
                    pass.set_vertex_buffer(0, draw.vbuf.slice(..));
                    pass.set_index_buffer(draw.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..draw.idx_count, 0, 0..1);
                }
            }
        }

        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &resolve_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback_buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bpr),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(std::iter::once(encoder.finish()));

        let slice = readback_buf.slice(..);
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
        let mut out = vec![0u8; (unpadded_bpr * h) as usize];
        for row in 0..h as usize {
            let src_start = row * padded_bpr as usize;
            let dst_start = row * unpadded_bpr as usize;
            out[dst_start..dst_start + unpadded_bpr as usize]
                .copy_from_slice(&mapped[src_start..src_start + unpadded_bpr as usize]);
        }
        drop(mapped);
        readback_buf.unmap();
        Ok(out)
    }
}

fn assemble_custom_wgsl(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.contains("fn vs_main") && trimmed.contains("fn fs_main") {
        trimmed.to_string()
    } else if trimmed.contains("fn fs_main") {
        format!("{FULLSCREEN_WGSL_HEADER}\n{trimmed}")
    } else {
        format!(
            "{FULLSCREEN_WGSL_HEADER}\n@fragment\nfn fs_main(in: VsOut) -> @location(0) vec4<f32> {{\n{trimmed}\n}}\n"
        )
    }
}

fn pack_shader_uniforms(width: f32, height: f32, sh: &lightitup_protocol::Shader3dSpec) -> ShaderUniforms {
    let u = |idx: usize| sh.uniforms.get(idx).copied().unwrap_or(0.0);
    let b = |idx: usize| sh.audio_bands.get(idx).copied().unwrap_or(0.0);
    ShaderUniforms {
        resolution_time: [width, height, sh.time, width / height.max(1.0)],
        params0: [u(0), u(1), u(2), u(3)],
        params1: [u(4), u(5), u(6), u(7)],
        fft: [
            [b(0), b(1), b(2), b(3)],
            [b(4), b(5), b(6), b(7)],
            [b(8), b(9), b(10), b(11)],
            [b(12), b(13), b(14), b(15)],
        ],
    }
}

fn pack_scene_uniforms(scene: &Scene3dSpec, aspect: f32) -> SceneUniforms {
    let view_proj = compute_view_proj(&scene.camera, aspect);
    let amb = scene
        .ambient_color
        .as_deref()
        .and_then(parse_color)
        .unwrap_or(Rgba::WHITE);

    let default_lights;
    let lights = if scene.lights.is_empty() {
        default_lights = vec![
            lightitup_protocol::Light3dSpec {
                position: [4.0, 6.0, 5.0],
                color: "#ffffff".into(),
                intensity: 1.25,
                kind: lightitup_protocol::LightKind::Directional,
                ..Default::default()
            },
            lightitup_protocol::Light3dSpec {
                position: [-4.0, -2.0, -3.0],
                color: "#89b4fa".into(),
                intensity: 0.45,
                kind: lightitup_protocol::LightKind::Directional,
                ..Default::default()
            },
        ];
        &default_lights[..]
    } else {
        &scene.lights[..]
    };

    let mut light_dirs = [[0.0f32; 4]; 4];
    let mut light_colors = [[0.0f32; 4]; 4];
    let count = lights.len().min(4);
    for (i, l) in lights.iter().take(4).enumerate() {
        let is_point = if l.kind == lightitup_protocol::LightKind::Point {
            1.0
        } else {
            0.0
        };
        light_dirs[i] = [l.position[0], l.position[1], l.position[2], is_point];
        let col = parse_color(&l.color).unwrap_or(Rgba::WHITE);
        light_colors[i] = [col.r, col.g, col.b, l.intensity];
    }

    SceneUniforms {
        view_proj,
        camera_pos: [scene.camera.position[0], scene.camera.position[1], scene.camera.position[2], 1.0],
        ambient: [amb.r, amb.g, amb.b, scene.ambient_intensity.max(0.0)],
        light_dirs,
        light_colors,
        counts: [count as u32, 0, 0, 0],
    }
}

fn pack_mesh_uniforms(m: &Mesh3dSpec) -> MeshUniforms {
    let model = mat4_trs(m.position, m.rotation_deg, m.scale);
    let (nc0, nc1, nc2) = mat3_normal_cols(m.rotation_deg, m.scale);
    let col = parse_color(&m.color).unwrap_or(Rgba {
        r: 1.0,
        g: 0.35,
        b: 0.21,
        a: 1.0,
    });
    let em = m
        .emissive
        .as_deref()
        .and_then(parse_color)
        .unwrap_or(Rgba::TRANSPARENT);
    MeshUniforms {
        model,
        normal_c0: nc0,
        normal_c1: nc1,
        normal_c2: nc2,
        base_color: [col.r, col.g, col.b, (col.a * m.opacity).clamp(0.0, 1.0)],
        emissive: [em.r, em.g, em.b, em.a],
        material: [m.metalness, m.roughness, 0.0, 0.0],
    }
}

fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn norm3(v: [f32; 3]) -> [f32; 3] {
    let len = dot3(v, v).sqrt();
    if len > 1e-6 {
        [v[0] / len, v[1] / len, v[2] / len]
    } else {
        [0.0, 1.0, 0.0]
    }
}

fn mat4_mul(a: &[[f32; 4]; 4], b: &[[f32; 4]; 4]) -> [[f32; 4]; 4] {
    let mut out = [[0.0f32; 4]; 4];
    for c in 0..4 {
        for r in 0..4 {
            out[c][r] = (0..4).map(|k| a[k][r] * b[c][k]).sum();
        }
    }
    out
}

fn compute_view_proj(cam: &Camera3dSpec, aspect: f32) -> [[f32; 4]; 4] {
    let f = norm3(sub3(cam.target, cam.position));
    let mut r = cross3(f, cam.up);
    if dot3(r, r) < 1e-6 {
        r = cross3(f, [0.0, 0.0, 1.0]);
    }
    r = norm3(r);
    let u = cross3(r, f);

    let view = [
        [r[0], u[0], -f[0], 0.0],
        [r[1], u[1], -f[1], 0.0],
        [r[2], u[2], -f[2], 0.0],
        [-dot3(r, cam.position), -dot3(u, cam.position), dot3(f, cam.position), 1.0],
    ];

    let fov = cam.fov_deg.clamp(10.0, 140.0).to_radians();
    let t = (fov * 0.5).tan();
    let near = cam.near.max(0.01);
    let far = cam.far.max(near + 1.0);
    let y_scale = 1.0 / t;
    let x_scale = y_scale / aspect.max(0.05);
    let z_a = far / (near - far);
    let z_b = (far * near) / (near - far);

    let proj = [
        [x_scale, 0.0, 0.0, 0.0],
        [0.0, y_scale, 0.0, 0.0],
        [0.0, 0.0, z_a, -1.0],
        [0.0, 0.0, z_b, 0.0],
    ];
    mat4_mul(&proj, &view)
}

fn mat3_rot_xyz(rot_deg: [f32; 3]) -> [[f32; 3]; 3] {
    let (sx, cx) = rot_deg[0].to_radians().sin_cos();
    let (sy, cy) = rot_deg[1].to_radians().sin_cos();
    let (sz, cz) = rot_deg[2].to_radians().sin_cos();

    // Column-major R = Rz * Ry * Rx
    [
        [cy * cz, cy * sz, -sy],
        [sx * sy * cz - cx * sz, sx * sy * sz + cx * cz, sx * cy],
        [cx * sy * cz + sx * sz, cx * sy * sz - sx * cz, cx * cy],
    ]
}

fn mat4_trs(pos: [f32; 3], rot_deg: [f32; 3], scale: [f32; 3]) -> [[f32; 4]; 4] {
    let rot = mat3_rot_xyz(rot_deg);
    [
        [rot[0][0] * scale[0], rot[0][1] * scale[0], rot[0][2] * scale[0], 0.0],
        [rot[1][0] * scale[1], rot[1][1] * scale[1], rot[1][2] * scale[1], 0.0],
        [rot[2][0] * scale[2], rot[2][1] * scale[2], rot[2][2] * scale[2], 0.0],
        [pos[0], pos[1], pos[2], 1.0],
    ]
}

fn mat3_normal_cols(rot_deg: [f32; 3], scale: [f32; 3]) -> ([f32; 4], [f32; 4], [f32; 4]) {
    let rot = mat3_rot_xyz(rot_deg);
    let inv = [
        if scale[0].abs() > 1e-5 { 1.0 / scale[0] } else { 1.0 },
        if scale[1].abs() > 1e-5 { 1.0 / scale[1] } else { 1.0 },
        if scale[2].abs() > 1e-5 { 1.0 / scale[2] } else { 1.0 },
    ];
    (
        [rot[0][0] * inv[0], rot[0][1] * inv[0], rot[0][2] * inv[0], 0.0],
        [rot[1][0] * inv[1], rot[1][1] * inv[1], rot[1][2] * inv[1], 0.0],
        [rot[2][0] * inv[2], rot[2][1] * inv[2], rot[2][2] * inv[2], 0.0],
    )
}

fn vtx(p: [f32; 3], n: [f32; 3]) -> Vertex3d {
    Vertex3d {
        position: p,
        normal: norm3(n),
        color: [1.0, 1.0, 1.0, 1.0],
    }
}

fn triangles_to_wireframe_lines(tris: &[u32]) -> Vec<u32> {
    let mut seen: HashSet<(u32, u32)> = HashSet::with_capacity(tris.len());
    let mut lines = Vec::with_capacity(tris.len() * 2);
    for tri in tris.chunks_exact(3) {
        for &(a, b) in &[(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])] {
            let edge = if a < b { (a, b) } else { (b, a) };
            if seen.insert(edge) {
                lines.push(edge.0);
                lines.push(edge.1);
            }
        }
    }
    lines
}

fn build_primitive_geometry(
    primitive: &str,
    segments: Option<u32>,
    wireframe: bool,
) -> (Vec<Vertex3d>, Vec<u32>) {
    let (verts, indices) = match primitive.trim().to_ascii_lowercase().as_str() {
        "cube" | "box" => build_cube(),
        "sphere" => build_uv_sphere(segments.unwrap_or(28).clamp(8, 64)),
        "icosphere" | "ico" => build_icosphere(segments.unwrap_or(2).clamp(0, 3)),
        "torus" | "donut" => build_torus(
            0.78,
            0.25,
            segments.unwrap_or(36).clamp(12, 72),
            (segments.unwrap_or(36) / 2).clamp(8, 36),
        ),
        "cylinder" => build_cylinder(0.65, 1.4, segments.unwrap_or(28).clamp(8, 64)),
        "cone" => build_cone(0.75, 1.5, segments.unwrap_or(28).clamp(8, 64)),
        "octahedron" | "diamond" => build_octahedron(),
        "plane" | "quad" => build_plane(),
        "ring" => build_ring(0.7, 1.0, segments.unwrap_or(36).clamp(12, 72)),
        _ => build_cube(),
    };
    if wireframe {
        let line_idx = if matches!(primitive.trim().to_ascii_lowercase().as_str(), "cube" | "box") {
            cube_wireframe_indices()
        } else {
            triangles_to_wireframe_lines(&indices)
        };
        (verts, line_idx)
    } else {
        (verts, indices)
    }
}

fn push_quad(verts: &mut Vec<Vertex3d>, indices: &mut Vec<u32>, pts: [[f32; 3]; 4], n: [f32; 3]) {
    let base = verts.len() as u32;
    for p in pts {
        verts.push(vtx(p, n));
    }
    indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

fn build_cube() -> (Vec<Vertex3d>, Vec<u32>) {
    let s = 0.72;
    let mut v = Vec::with_capacity(24);
    let mut i = Vec::with_capacity(36);
    push_quad(&mut v, &mut i, [[-s, -s, s], [s, -s, s], [s, s, s], [-s, s, s]], [0.0, 0.0, 1.0]);
    push_quad(&mut v, &mut i, [[s, -s, -s], [-s, -s, -s], [-s, s, -s], [s, s, -s]], [0.0, 0.0, -1.0]);
    push_quad(&mut v, &mut i, [[s, -s, s], [s, -s, -s], [s, s, -s], [s, s, s]], [1.0, 0.0, 0.0]);
    push_quad(&mut v, &mut i, [[-s, -s, -s], [-s, -s, s], [-s, s, s], [-s, s, -s]], [-1.0, 0.0, 0.0]);
    push_quad(&mut v, &mut i, [[-s, s, s], [s, s, s], [s, s, -s], [-s, s, -s]], [0.0, 1.0, 0.0]);
    push_quad(&mut v, &mut i, [[-s, -s, -s], [s, -s, -s], [s, -s, s], [-s, -s, s]], [0.0, -1.0, 0.0]);
    (v, i)
}

fn cube_wireframe_indices() -> Vec<u32> {
    vec![
        0, 1, 1, 2, 2, 3, 3, 0, // front
        4, 5, 5, 6, 6, 7, 7, 4, // back
        0, 5, 1, 4, 2, 7, 3, 6, // struts
    ]
}

fn build_plane() -> (Vec<Vertex3d>, Vec<u32>) {
    let mut v = Vec::with_capacity(4);
    let mut i = Vec::with_capacity(6);
    push_quad(
        &mut v,
        &mut i,
        [[-1.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 0.0, -1.0], [-1.0, 0.0, -1.0]],
        [0.0, 1.0, 0.0],
    );
    (v, i)
}

fn build_octahedron() -> (Vec<Vertex3d>, Vec<u32>) {
    let top = [0.0, 1.05, 0.0];
    let bot = [0.0, -1.05, 0.0];
    let ring = [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
    let mut verts = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(24);
    for k in 0..4 {
        let a = ring[k];
        let b = ring[(k + 1) % 4];
        let n_up = cross3(sub3(a, top), sub3(b, top));
        let base = verts.len() as u32;
        verts.push(vtx(top, n_up));
        verts.push(vtx(a, n_up));
        verts.push(vtx(b, n_up));
        indices.extend_from_slice(&[base, base + 1, base + 2]);

        let n_dn = cross3(sub3(b, bot), sub3(a, bot));
        let base2 = verts.len() as u32;
        verts.push(vtx(bot, n_dn));
        verts.push(vtx(b, n_dn));
        verts.push(vtx(a, n_dn));
        indices.extend_from_slice(&[base2, base2 + 1, base2 + 2]);
    }
    (verts, indices)
}

fn build_uv_sphere(segs: u32) -> (Vec<Vertex3d>, Vec<u32>) {
    let stacks = (segs / 2).max(6);
    let slices = segs;
    let mut verts = Vec::new();
    let mut indices = Vec::new();
    for st in 0..=stacks {
        let phi = std::f32::consts::PI * (st as f32 / stacks as f32);
        let (sp, cp) = phi.sin_cos();
        for sl in 0..=slices {
            let theta = std::f32::consts::TAU * (sl as f32 / slices as f32);
            let (st_th, ct_th) = theta.sin_cos();
            let p = [sp * ct_th, cp, sp * st_th];
            verts.push(vtx(p, p));
        }
    }
    let stride = slices + 1;
    for st in 0..stacks {
        for sl in 0..slices {
            let a = st * stride + sl;
            let b = a + stride;
            indices.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    (verts, indices)
}

fn build_icosphere(subdiv: u32) -> (Vec<Vertex3d>, Vec<u32>) {
    let t = (1.0 + 5.0f32.sqrt()) * 0.5;
    let raw = [
        [-1.0, t, 0.0], [1.0, t, 0.0], [-1.0, -t, 0.0], [1.0, -t, 0.0],
        [0.0, -1.0, t], [0.0, 1.0, t], [0.0, -1.0, -t], [0.0, 1.0, -t],
        [t, 0.0, -1.0], [t, 0.0, 1.0], [-t, 0.0, -1.0], [-t, 0.0, 1.0],
    ];
    let mut positions: Vec<[f32; 3]> = raw.into_iter().map(norm3).collect();
    let mut tris: Vec<[u32; 3]> = vec![
        [0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11],
        [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8],
        [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9],
        [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1],
    ];

    for _ in 0..subdiv {
        let mut mid_cache: HashMap<(u32, u32), u32> = HashMap::new();
        let mut next = Vec::with_capacity(tris.len() * 4);
        let mut midpoint = |a: u32, b: u32| -> u32 {
            let key = if a < b { (a, b) } else { (b, a) };
            if let Some(&idx) = mid_cache.get(&key) {
                return idx;
            }
            let pa = positions[a as usize];
            let pb = positions[b as usize];
            let m = norm3([(pa[0] + pb[0]) * 0.5, (pa[1] + pb[1]) * 0.5, (pa[2] + pb[2]) * 0.5]);
            let idx = positions.len() as u32;
            positions.push(m);
            mid_cache.insert(key, idx);
            idx
        };
        for [a, b, c] in tris {
            let ab = midpoint(a, b);
            let bc = midpoint(b, c);
            let ca = midpoint(c, a);
            next.push([a, ab, ca]);
            next.push([b, bc, ab]);
            next.push([c, ca, bc]);
            next.push([ab, bc, ca]);
        }
        tris = next;
    }

    let verts = positions.into_iter().map(|p| vtx(p, p)).collect();
    let indices = tris.into_iter().flatten().collect();
    (verts, indices)
}

fn build_torus(major_r: f32, minor_r: f32, major_segs: u32, minor_segs: u32) -> (Vec<Vertex3d>, Vec<u32>) {
    let mut verts = Vec::new();
    let mut indices = Vec::new();
    for i in 0..=major_segs {
        let u = std::f32::consts::TAU * (i as f32 / major_segs as f32);
        let (su, cu) = u.sin_cos();
        for j in 0..=minor_segs {
            let v = std::f32::consts::TAU * (j as f32 / minor_segs as f32);
            let (sv, cv) = v.sin_cos();
            let ring_r = major_r + minor_r * cv;
            let p = [ring_r * cu, minor_r * sv, ring_r * su];
            let n = [cv * cu, sv, cv * su];
            verts.push(vtx(p, n));
        }
    }
    let stride = minor_segs + 1;
    for i in 0..major_segs {
        for j in 0..minor_segs {
            let a = i * stride + j;
            let b = a + stride;
            indices.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    (verts, indices)
}

fn build_cylinder(radius: f32, height: f32, segs: u32) -> (Vec<Vertex3d>, Vec<u32>) {
    let half_h = height * 0.5;
    let mut verts = Vec::new();
    let mut indices = Vec::new();
    for s in 0..=segs {
        let a = std::f32::consts::TAU * (s as f32 / segs as f32);
        let (sa, ca) = a.sin_cos();
        let n = [ca, 0.0, sa];
        verts.push(vtx([radius * ca, half_h, radius * sa], n));
        verts.push(vtx([radius * ca, -half_h, radius * sa], n));
    }
    for s in 0..segs {
        let i0 = s * 2;
        indices.extend_from_slice(&[i0, i0 + 1, i0 + 2, i0 + 2, i0 + 1, i0 + 3]);
    }
    // Top & bottom caps
    let top_c = verts.len() as u32;
    verts.push(vtx([0.0, half_h, 0.0], [0.0, 1.0, 0.0]));
    for s in 0..=segs {
        let a = std::f32::consts::TAU * (s as f32 / segs as f32);
        let (sa, ca) = a.sin_cos();
        verts.push(vtx([radius * ca, half_h, radius * sa], [0.0, 1.0, 0.0]));
    }
    for s in 0..segs {
        indices.extend_from_slice(&[top_c, top_c + 1 + s, top_c + 2 + s]);
    }
    let bot_c = verts.len() as u32;
    verts.push(vtx([0.0, -half_h, 0.0], [0.0, -1.0, 0.0]));
    for s in 0..=segs {
        let a = std::f32::consts::TAU * (s as f32 / segs as f32);
        let (sa, ca) = a.sin_cos();
        verts.push(vtx([radius * ca, -half_h, radius * sa], [0.0, -1.0, 0.0]));
    }
    for s in 0..segs {
        indices.extend_from_slice(&[bot_c, bot_c + 2 + s, bot_c + 1 + s]);
    }
    (verts, indices)
}

fn build_cone(radius: f32, height: f32, segs: u32) -> (Vec<Vertex3d>, Vec<u32>) {
    let half_h = height * 0.5;
    let mut verts = Vec::new();
    let mut indices = Vec::new();
    for s in 0..=segs {
        let a = std::f32::consts::TAU * (s as f32 / segs as f32);
        let (sa, ca) = a.sin_cos();
        let n = norm3([ca, radius / height.max(0.1), sa]);
        verts.push(vtx([0.0, half_h, 0.0], n));
        verts.push(vtx([radius * ca, -half_h, radius * sa], n));
    }
    for s in 0..segs {
        let i0 = s * 2;
        indices.extend_from_slice(&[i0, i0 + 1, i0 + 3]);
    }
    let bot_c = verts.len() as u32;
    verts.push(vtx([0.0, -half_h, 0.0], [0.0, -1.0, 0.0]));
    for s in 0..=segs {
        let a = std::f32::consts::TAU * (s as f32 / segs as f32);
        let (sa, ca) = a.sin_cos();
        verts.push(vtx([radius * ca, -half_h, radius * sa], [0.0, -1.0, 0.0]));
    }
    for s in 0..segs {
        indices.extend_from_slice(&[bot_c, bot_c + 2 + s, bot_c + 1 + s]);
    }
    (verts, indices)
}

fn build_ring(inner_r: f32, outer_r: f32, segs: u32) -> (Vec<Vertex3d>, Vec<u32>) {
    let mut verts = Vec::new();
    let mut indices = Vec::new();
    for &(y, n) in &[(0.03f32, [0.0f32, 1.0, 0.0]), (-0.03, [0.0, -1.0, 0.0])] {
        let base = verts.len() as u32;
        for s in 0..=segs {
            let a = std::f32::consts::TAU * (s as f32 / segs as f32);
            let (sa, ca) = a.sin_cos();
            verts.push(vtx([inner_r * ca, y, inner_r * sa], n));
            verts.push(vtx([outer_r * ca, y, outer_r * sa], n));
        }
        for s in 0..segs {
            let i0 = base + s * 2;
            if y > 0.0 {
                indices.extend_from_slice(&[i0, i0 + 2, i0 + 1, i0 + 1, i0 + 2, i0 + 3]);
            } else {
                indices.extend_from_slice(&[i0, i0 + 1, i0 + 2, i0 + 1, i0 + 3, i0 + 2]);
            }
        }
    }
    (verts, indices)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lightitup_protocol::{Light3dSpec, Shader3dSpec};

    #[test]
    fn renders_3d_meshes_and_rejects_invalid_wgsl() {
        let info = probe_3d_gpu();
        assert!(info.available, "DX12 adapter should be available: {info:?}");

        let mut renderer = Wgpu3dRenderer::new().expect("wgpu 3d renderer");
        let scene = Scene3dSpec {
            clear_color: Some("rgba(0,0,0,0)".into()),
            ambient_color: None,
            ambient_intensity: 0.4,
            camera: Camera3dSpec {
                position: [0.0, 0.9, 3.2],
                ..Default::default()
            },
            lights: vec![Light3dSpec {
                position: [3.0, 4.0, 3.0],
                color: "#ffffff".into(),
                intensity: 1.4,
                kind: lightitup_protocol::LightKind::Directional,
                ..Default::default()
            }],
            meshes: vec![Mesh3dSpec {
                primitive: "torus".into(),
                rotation_deg: [28.0, 35.0, 0.0],
                color: "#ff5a36".into(),
                metalness: 0.7,
                roughness: 0.25,
                ..Default::default()
            }],
            shader: None,
            ..Default::default()
        };
        let bgra = renderer.render_scene_bgra(&scene, 128, 128).expect("torus render");
        assert_eq!(bgra.len(), 128 * 128 * 4);
        // Top-left corner stays transparent while torus center pixels are opaque & lit.
        assert_eq!(bgra[3], 0, "corner pixel should remain transparent");
        let lit = bgra.chunks_exact(4).filter(|p| p[3] > 200).count();
        assert!(lit > 500, "expected shaded torus pixels, got {lit}");

        let sh_scene = Scene3dSpec {
            shader: Some(Shader3dSpec {
                wgsl: "return vec4<f32>(in.uv.x, in.uv.y, 0.8, 1.0);".into(),
                time: 0.5,
                ..Default::default()
            }),
            ..Default::default()
        };
        let sh_bgra = renderer.render_scene_bgra(&sh_scene, 64, 64).expect("shader render");
        assert!(sh_bgra.chunks_exact(4).all(|p| p[3] == 255));

        let bad_scene = Scene3dSpec {
            shader: Some(Shader3dSpec {
                wgsl: "not valid wgsl syntax @@@".into(),
                ..Default::default()
            }),
            ..Default::default()
        };
        let err = renderer.render_scene_bgra(&bad_scene, 64, 64);
        assert!(err.is_err(), "invalid WGSL should return Err cleanly without panicking");
    }
}
