//! Static glTF 2.0 (`.glb` / `.gltf`) → GPU-ready parts with PBR materials. External buffers and
//! images resolve relative to the model and must stay inside the widget's `assets/` folder.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use lightitup_protocol::{Diagnostic, Geometry3dSpec};
use wgpu::util::DeviceExt;

use super::camera::{Aabb, IDENTITY, M4, mat4_inverse, mat4_mul, normal_matrix, norm3, transform_point};
use super::geometry::{Vertex3d, build_custom};
use super::textures::{GpuTexture, decode_ldr_bytes, read_bytes, upload_rgba8};

const MODEL_CACHE_CAP: usize = 16;
const SUPPORTED_REQUIRED: &[&str] = &["KHR_materials_emissive_strength"];

/// glTF metallic-roughness material in linear space, with textures in the engine's slot order
/// (map, normalMap, roughnessMap(G), metalnessMap(B), emissiveMap, aoMap(R)).
pub(crate) struct ModelMaterial {
    pub base_color: [f32; 4],
    pub metalness: f32,
    pub roughness: f32,
    pub emissive: [f32; 3],
    pub normal_scale: f32,
    pub maps: [Option<Arc<GpuTexture>>; 6],
    pub double_sided: bool,
    pub blend: bool,
    pub alpha_cutoff: Option<f32>,
}

#[derive(Clone)]
pub(crate) struct MorphTargetData {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub tangents: Vec<[f32; 3]>,
}

pub(crate) struct ModelPart {
    pub vbuf: wgpu::Buffer,
    pub ibuf: wgpu::Buffer,
    pub indices: Vec<u32>,
    pub base_vertices: Vec<Vertex3d>,
    pub morph_targets: Vec<MorphTargetData>,
    pub joints: Option<Vec<[u16; 4]>>,
    pub weights: Option<Vec<[f32; 4]>>,
    pub default_weights: Vec<f32>,
    pub node_index: usize,
    pub skin_index: Option<usize>,
    pub local: M4,
    pub local_aabb: Option<Aabb>,
    pub material: Arc<ModelMaterial>,
}

impl ModelPart {
    pub fn has_deformers(&self) -> bool {
        self.skin_index.is_some() || !self.morph_targets.is_empty()
    }
}

#[derive(Clone)]
pub(crate) struct GltfNode {
    pub translation: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
    pub children: Vec<usize>,
    pub mesh_weights: Vec<f32>,
}

#[derive(Clone, Copy)]
pub(crate) enum AnimInterp {
    Step,
    Linear,
    CubicSpline,
}

pub(crate) enum AnimOutputs {
    Translation(Vec<[f32; 3]>),
    Rotation(Vec<[f32; 4]>),
    Scale(Vec<[f32; 3]>),
    Weights(Vec<f32>),
}

pub(crate) struct AnimChannel {
    pub node_index: usize,
    pub interp: AnimInterp,
    pub inputs: Vec<f32>,
    pub outputs: AnimOutputs,
}

pub(crate) struct GltfAnimation {
    pub name: Option<String>,
    pub duration: f32,
    pub channels: Vec<AnimChannel>,
}

pub(crate) struct GltfSkin {
    pub joints: Vec<usize>,
    pub inverse_bind_matrices: Vec<M4>,
}

pub(crate) struct LoadedModel {
    pub parts: Vec<ModelPart>,
    pub nodes: Vec<GltfNode>,
    pub root_nodes: Vec<usize>,
    pub animations: Vec<GltfAnimation>,
    pub skins: Vec<GltfSkin>,
}

pub(crate) struct CpuModelPart {
    pub indices: Vec<u32>,
    pub base_vertices: Vec<Vertex3d>,
    pub morph_targets: Vec<MorphTargetData>,
    pub joints: Option<Vec<[u16; 4]>>,
    pub weights: Option<Vec<[f32; 4]>>,
    pub default_weights: Vec<f32>,
    pub node_index: usize,
    pub skin_index: Option<usize>,
    pub local: M4,
    pub local_aabb: Option<Aabb>,
}

impl CpuModelPart {
    pub fn has_deformers(&self) -> bool {
        !self.morph_targets.is_empty() || self.skin_index.is_some()
    }
}

pub(crate) struct CpuModel {
    pub parts: Vec<CpuModelPart>,
    pub nodes: Vec<GltfNode>,
    pub root_nodes: Vec<usize>,
    pub animations: Vec<GltfAnimation>,
    pub skins: Vec<GltfSkin>,
}

#[derive(Default)]
struct CpuModelCache {
    entries: HashMap<(String, u128, u64), (Arc<CpuModel>, u64)>,
    clock: u64,
}

fn cpu_model_cache_key(uri: &str) -> (String, u128, u64) {
    let meta = (!uri.starts_with("data:")).then(|| std::fs::metadata(uri).ok()).flatten();
    (
        uri.to_string(),
        meta.as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0),
        meta.map(|m| m.len()).unwrap_or(0),
    )
}

pub(crate) fn load_cpu_model_cached(uri: &str) -> Option<Arc<CpuModel>> {
    static CACHE: std::sync::OnceLock<std::sync::Mutex<CpuModelCache>> = std::sync::OnceLock::new();
    let mutex = CACHE.get_or_init(|| std::sync::Mutex::new(CpuModelCache::default()));
    let key = cpu_model_cache_key(uri);
    if let Ok(mut guard) = mutex.lock() {
        guard.clock += 1;
        let tick = guard.clock;
        if let Some((m, used)) = guard.entries.get_mut(&key) {
            *used = tick;
            return Some(m.clone());
        }
    }
    let mut diags = Vec::new();
    let parsed = load_cpu_model(uri, &mut diags, "pick")?;
    let arc = Arc::new(parsed);
    if let Ok(mut guard) = mutex.lock() {
        guard.clock += 1;
        let tick = guard.clock;
        if guard.entries.len() >= 16
            && let Some(old) = guard.entries.iter().min_by_key(|(_, (_, u))| *u).map(|(k, _)| k.clone())
        {
            guard.entries.remove(&old);
        }
        guard.entries.insert(key, (arc.clone(), tick));
    }
    Some(arc)
}

pub(crate) struct EvaluatedPose {
    pub node_worlds: Vec<M4>,
    pub node_weights: Vec<Vec<f32>>,
    pub skin_matrices: Vec<Vec<M4>>,
}

#[derive(Default)]
pub(crate) struct ModelCache {
    entries: HashMap<(String, u128, u64), (Arc<LoadedModel>, u64)>,
    clock: u64,
}

impl ModelCache {
    pub fn get(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, uri: &str, diags: &mut Vec<Diagnostic>, source: &str) -> Option<Arc<LoadedModel>> {
        let meta = (!uri.starts_with("data:")).then(|| std::fs::metadata(uri).ok()).flatten();
        let key = (
            uri.to_string(),
            meta.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0),
            meta.map(|m| m.len()).unwrap_or(0),
        );
        self.clock += 1;
        if let Some((m, used)) = self.entries.get_mut(&key) {
            *used = self.clock;
            return Some(m.clone());
        }
        let model = Arc::new(load_model(device, queue, uri, diags, source)?);
        self.entries.insert(key, (model.clone(), self.clock));
        if self.entries.len() > MODEL_CACHE_CAP
            && let Some(old) = self.entries.iter().min_by_key(|(_, (_, u))| *u).map(|(k, _)| k.clone())
        {
            self.entries.remove(&old);
        }
        Some(model)
    }
}

/// Nearest ancestor named `assets` (resolve_widget_assets guarantees bundle models live under it).
fn assets_root(model: &Path) -> Option<PathBuf> {
    model.ancestors().skip(1).find(|a| a.file_name().is_some_and(|n| n.eq_ignore_ascii_case("assets"))).and_then(|a| a.canonicalize().ok())
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("zz"), 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Reads an external glTF resource confined to the bundle's assets folder.
fn read_external(model: &str, uri: &str) -> Result<Vec<u8>, (&'static str, String)> {
    if uri.starts_with("data:") {
        return read_bytes(uri).map_err(|e| ("asset_decode_failed", e));
    }
    let base = Path::new(model).parent().ok_or(("asset_path_rejected", format!("`{uri}`: model has no folder")))?;
    let root = assets_root(Path::new(model))
        .ok_or(("asset_path_rejected", format!("`{uri}`: external files are only allowed for models inside assets/")))?;
    // Lexical check first, so escapes are rejected whether or not the target exists.
    let base = base.canonicalize().map_err(|_| ("asset_not_found", format!("`{uri}`: model folder missing")))?;
    let mut lexical = base.clone();
    for c in Path::new(&percent_decode(uri)).components() {
        match c {
            std::path::Component::Normal(n) => lexical.push(n),
            std::path::Component::ParentDir => {
                lexical.pop();
            }
            std::path::Component::CurDir => {}
            _ => return Err(("asset_path_rejected", format!("`{uri}` must be a relative path"))),
        }
    }
    if !lexical.starts_with(&root) {
        return Err(("asset_path_rejected", format!("`{uri}` resolves outside the widget's assets/ folder")));
    }
    let canon = lexical.canonicalize().map_err(|_| ("asset_not_found", format!("`{uri}` referenced by the model does not exist")))?;
    if !canon.starts_with(&root) {
        return Err(("asset_path_rejected", format!("`{uri}` resolves outside the widget's assets/ folder")));
    }
    std::fs::read(&canon).map_err(|e| ("asset_decode_failed", format!("`{uri}`: {e}")))
}

/// The JSON chunk of a .glb, or the whole .gltf.
fn json_of(bytes: &[u8]) -> Option<serde_json::Value> {
    if bytes.starts_with(b"glTF") {
        let len = u32::from_le_bytes(bytes.get(12..16)?.try_into().ok()?) as usize;
        serde_json::from_slice(bytes.get(20..20 + len)?).ok()
    } else {
        serde_json::from_slice(bytes).ok()
    }
}

struct ParsedGltfBase {
    shown: String,
    gltf: gltf::Gltf,
    buffers: Vec<Vec<u8>>,
    nodes: Vec<GltfNode>,
    skins: Vec<GltfSkin>,
    animations: Vec<GltfAnimation>,
}

fn parse_gltf_base(uri: &str, diags: &mut Vec<Diagnostic>, source: &str) -> Option<ParsedGltfBase> {
    let shown = if uri.starts_with("data:") { "data: URI".to_string() } else { uri.to_string() };
    let fail = |diags: &mut Vec<Diagnostic>, code: &str, msg: String| {
        diags.push(Diagnostic::error(code, msg).with_source(source));
        None
    };
    let bytes = match read_bytes(uri) {
        Ok(b) => b,
        Err(e) => return fail(diags, "asset_decode_failed", e),
    };
    if let Some(req) = json_of(&bytes).as_ref().and_then(|j| j.get("extensionsRequired")).and_then(|v| v.as_array()) {
        let bad: Vec<&str> = req.iter().filter_map(|v| v.as_str()).filter(|e| !SUPPORTED_REQUIRED.contains(e)).collect();
        if !bad.is_empty() {
            diags.push(
                Diagnostic::error("gltf_unsupported_extension", format!("`{shown}` requires {}", bad.join(", ")))
                    .with_hint("re-export without mesh compression (Draco/meshopt), e.g. with gltf-transform or Blender")
                    .with_source(source),
            );
            return None;
        }
    }
    let gltf = match gltf::Gltf::from_slice(&bytes) {
        Ok(g) => g,
        Err(e) => return fail(diags, "asset_decode_failed", format!("`{shown}` is not valid glTF 2.0: {e}")),
    };
    let doc = &gltf.document;
    let mut ignored = Vec::new();
    if doc.cameras().len() > 0 {
        ignored.push("cameras");
    }
    if doc.extensions_used().any(|e| e == "KHR_lights_punctual") {
        ignored.push("KHR_lights_punctual");
    }
    if !ignored.is_empty() {
        diags.push(
            Diagnostic::warning("gltf_feature_ignored", format!("`{shown}`: {} are not supported yet", ignored.join(", ")))
                .with_source(source),
        );
    }

    let mut buffers = Vec::new();
    for b in doc.buffers() {
        let data = match b.source() {
            gltf::buffer::Source::Bin => match gltf.blob.as_deref() {
                Some(d) => d.to_vec(),
                None => return fail(diags, "asset_decode_failed", format!("`{shown}`: missing GLB binary chunk")),
            },
            gltf::buffer::Source::Uri(u) => match read_external(uri, u) {
                Ok(d) => d,
                Err((code, msg)) => return fail(diags, code, msg),
            },
        };
        if data.len() < b.length() {
            return fail(diags, "asset_decode_failed", format!("`{shown}`: buffer {} is truncated", b.index()));
        }
        buffers.push(data);
    }

    let mut nodes: Vec<GltfNode> = doc
        .nodes()
        .map(|node| {
            let (translation, rotation, scale) = node.transform().decomposed();
            let mesh_weights = node
                .weights()
                .map(|w| w.to_vec())
                .or_else(|| node.mesh().and_then(|m| m.weights().map(|w| w.to_vec())))
                .unwrap_or_default();
            GltfNode {
                translation,
                rotation,
                scale,
                children: node.children().map(|c| c.index()).collect(),
                mesh_weights,
            }
        })
        .collect();
    if nodes.is_empty() {
        nodes.push(GltfNode {
            translation: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            children: Vec::new(),
            mesh_weights: Vec::new(),
        });
    }

    let skins: Vec<GltfSkin> = doc
        .skins()
        .map(|skin| {
            let reader = skin.reader(|b| buffers.get(b.index()).map(Vec::as_slice));
            let joints: Vec<usize> = skin.joints().map(|j| j.index()).collect();
            let mut inverse_bind_matrices: Vec<M4> = reader
                .read_inverse_bind_matrices()
                .map(|it| it.collect())
                .unwrap_or_default();
            inverse_bind_matrices.resize(joints.len(), IDENTITY);
            GltfSkin {
                joints,
                inverse_bind_matrices,
            }
        })
        .collect();

    let animations: Vec<GltfAnimation> = doc
        .animations()
        .map(|anim| {
            let mut duration = 0.0f32;
            let mut channels = Vec::new();
            for ch in anim.channels() {
                let reader = ch.reader(|b| buffers.get(b.index()).map(Vec::as_slice));
                let Some(inputs_it) = reader.read_inputs() else { continue };
                let inputs: Vec<f32> = inputs_it.collect();
                if inputs.is_empty() {
                    continue;
                }
                if let Some(&last_t) = inputs.last()
                    && last_t.is_finite()
                {
                    duration = duration.max(last_t);
                }
                let interp = match ch.sampler().interpolation() {
                    gltf::animation::Interpolation::Step => AnimInterp::Step,
                    gltf::animation::Interpolation::Linear => AnimInterp::Linear,
                    gltf::animation::Interpolation::CubicSpline => AnimInterp::CubicSpline,
                };
                let Some(raw_out) = reader.read_outputs() else { continue };
                let outputs = match raw_out {
                    gltf::animation::util::ReadOutputs::Translations(it) => {
                        AnimOutputs::Translation(it.collect())
                    }
                    gltf::animation::util::ReadOutputs::Rotations(it) => {
                        AnimOutputs::Rotation(it.into_f32().collect())
                    }
                    gltf::animation::util::ReadOutputs::Scales(it) => {
                        AnimOutputs::Scale(it.collect())
                    }
                    gltf::animation::util::ReadOutputs::MorphTargetWeights(it) => {
                        AnimOutputs::Weights(it.into_f32().collect())
                    }
                };
                channels.push(AnimChannel {
                    node_index: ch.target().node().index(),
                    interp,
                    inputs,
                    outputs,
                });
            }
            GltfAnimation {
                name: anim.name().map(str::to_string),
                duration,
                channels,
            }
        })
        .collect();

    Some(ParsedGltfBase { shown, gltf, buffers, nodes, skins, animations })
}

fn build_cpu_part(
    prim: &gltf::Primitive,
    buffers: &[Vec<u8>],
    default_weights: &[f32],
    node_index: usize,
    skin_index: Option<usize>,
    local: M4,
    diags: &mut Vec<Diagnostic>,
    source: &str,
) -> Option<CpuModelPart> {
    if prim.mode() != gltf::mesh::Mode::Triangles {
        return None;
    }
    let reader = prim.reader(|b| buffers.get(b.index()).map(Vec::as_slice));
    let pos = reader.read_positions()?;
    let spec = Geometry3dSpec {
        positions: pos.flatten().collect(),
        normals: reader.read_normals().map(|n| n.flatten().collect()).unwrap_or_default(),
        uvs: reader.read_tex_coords(0).map(|t| t.into_f32().flatten().collect()).unwrap_or_default(),
        indices: reader.read_indices().map(|i| i.into_u32().collect()).unwrap_or_default(),
    };
    let mut gd = Vec::new();
    let Some(mut geo) = build_custom(&spec, &mut gd) else {
        diags.extend(gd.into_iter().map(|d| d.with_source(source)));
        return None;
    };
    if let Some(tangents) = reader.read_tangents() {
        for (v, t) in geo.vertices.iter_mut().zip(tangents) {
            v.tangent = t;
        }
    }
    let joints = reader.read_joints(0).map(|j| j.into_u16().collect::<Vec<[u16; 4]>>());
    let weights = reader.read_weights(0).map(|w| w.into_f32().collect::<Vec<[f32; 4]>>());
    let mut morph_targets = Vec::new();
    for (mp, mn, mt) in reader.read_morph_targets() {
        morph_targets.push(MorphTargetData {
            positions: mp.map(|p| p.collect()).unwrap_or_default(),
            normals: mn.map(|n| n.collect()).unwrap_or_default(),
            tangents: mt.map(|t| t.collect()).unwrap_or_default(),
        });
    }
    let local_aabb = Aabb::from_points(geo.vertices.iter().map(|v| v.position));
    Some(CpuModelPart {
        indices: geo.indices,
        base_vertices: geo.vertices,
        morph_targets,
        joints,
        weights,
        default_weights: default_weights.to_vec(),
        node_index,
        skin_index,
        local,
        local_aabb,
    })
}

fn load_cpu_model(uri: &str, diags: &mut Vec<Diagnostic>, source: &str) -> Option<CpuModel> {
    let parsed = parse_gltf_base(uri, diags, source)?;
    let doc = &parsed.gltf.document;
    let scene = doc.default_scene().or_else(|| doc.scenes().next())?;
    let root_nodes: Vec<usize> = scene.nodes().map(|n| n.index()).collect();
    let mut parts = Vec::new();
    let mut stack: Vec<(gltf::Node, M4)> = scene.nodes().map(|n| (n, IDENTITY)).collect();
    while let Some((node, parent)) = stack.pop() {
        let world = mat4_mul(&parent, &node.transform().matrix());
        for child in node.children() {
            stack.push((child, world));
        }
        let Some(mesh) = node.mesh() else { continue };
        let node_index = node.index();
        let skin_index = node.skin().map(|s| s.index());
        let default_weights = parsed.nodes[node_index].mesh_weights.clone();
        for prim in mesh.primitives() {
            if let Some(cp) = build_cpu_part(&prim, &parsed.buffers, &default_weights, node_index, skin_index, world, diags, source) {
                parts.push(cp);
            }
        }
    }
    (!parts.is_empty()).then_some(CpuModel {
        parts,
        nodes: parsed.nodes,
        root_nodes,
        animations: parsed.animations,
        skins: parsed.skins,
    })
}

pub(crate) fn load_model(device: &wgpu::Device, queue: &wgpu::Queue, uri: &str, diags: &mut Vec<Diagnostic>, source: &str) -> Option<LoadedModel> {
    let ParsedGltfBase { shown, gltf, buffers, nodes, skins, animations } = parse_gltf_base(uri, diags, source)?;
    let fail = |diags: &mut Vec<Diagnostic>, code: &str, msg: String| {
        diags.push(Diagnostic::error(code, msg).with_source(source));
        None
    };
    let doc = &gltf.document;

    // Images → GPU textures, decoded lazily per (image, colorspace).
    let mut images: HashMap<(usize, bool), Option<Arc<GpuTexture>>> = HashMap::new();
    let mut texture = |tex: Option<gltf::texture::Texture>, srgb: bool, diags: &mut Vec<Diagnostic>| -> Option<Arc<GpuTexture>> {
        let img = tex?.source();
        images
            .entry((img.index(), srgb))
            .or_insert_with(|| {
                let bytes = match img.source() {
                    gltf::image::Source::View { view, .. } => {
                        let buf = buffers.get(view.buffer().index())?;
                        buf.get(view.offset()..view.offset() + view.length()).map(<[u8]>::to_vec)
                    }
                    gltf::image::Source::Uri { uri: u, .. } => match read_external(uri, u) {
                        Ok(d) => Some(d),
                        Err((code, msg)) => {
                            diags.push(Diagnostic::error(code, msg).with_source(source));
                            None
                        }
                    },
                }?;
                match decode_ldr_bytes(&bytes) {
                    Ok((w, h, px)) => Some(Arc::new(upload_rgba8(device, queue, w, h, px, srgb, "gltf_tex"))),
                    Err(e) => {
                        diags.push(Diagnostic::error("asset_decode_failed", format!("`{shown}` image {}: {e}", img.index())).with_source(source));
                        None
                    }
                }
            })
            .clone()
    };

    let mut materials: HashMap<Option<usize>, Arc<ModelMaterial>> = HashMap::new();
    let mut parts = Vec::new();
    let Some(scene) = doc.default_scene().or_else(|| doc.scenes().next()) else {
        return fail(diags, "asset_decode_failed", format!("`{shown}` has no scene"));
    };
    let root_nodes: Vec<usize> = scene.nodes().map(|n| n.index()).collect();
    let mut stack: Vec<(gltf::Node, M4)> = scene.nodes().map(|n| (n, IDENTITY)).collect();
    while let Some((node, parent)) = stack.pop() {
        let world = mat4_mul(&parent, &node.transform().matrix());
        for child in node.children() {
            stack.push((child, world));
        }
        let Some(mesh) = node.mesh() else { continue };
        let node_index = node.index();
        let skin_index = node.skin().map(|s| s.index());
        let default_weights = nodes[node_index].mesh_weights.clone();
        for prim in mesh.primitives() {
            let Some(cp) = build_cpu_part(&prim, &buffers, &default_weights, node_index, skin_index, world, diags, source) else {
                continue;
            };
            let mat = prim.material();
            let material = materials
                .entry(mat.index())
                .or_insert_with(|| {
                    let pbr = mat.pbr_metallic_roughness();
                    let mr = pbr.metallic_roughness_texture().map(|i| i.texture());
                    let e = mat.emissive_factor();
                    let es = mat.emissive_strength().unwrap_or(1.0);
                    Arc::new(ModelMaterial {
                        base_color: pbr.base_color_factor(),
                        metalness: pbr.metallic_factor(),
                        roughness: pbr.roughness_factor(),
                        emissive: [e[0] * es, e[1] * es, e[2] * es],
                        normal_scale: mat.normal_texture().map(|n| n.scale()).unwrap_or(1.0),
                        maps: [
                            texture(pbr.base_color_texture().map(|i| i.texture()), true, diags),
                            texture(mat.normal_texture().map(|n| n.texture()), false, diags),
                            texture(mr.clone(), false, diags),
                            texture(mr, false, diags),
                            texture(mat.emissive_texture().map(|i| i.texture()), true, diags),
                            texture(mat.occlusion_texture().map(|o| o.texture()), false, diags),
                        ],
                        double_sided: mat.double_sided(),
                        blend: mat.alpha_mode() == gltf::material::AlphaMode::Blend,
                        alpha_cutoff: (mat.alpha_mode() == gltf::material::AlphaMode::Mask).then(|| mat.alpha_cutoff().unwrap_or(0.5)),
                    })
                })
                .clone();
            parts.push(ModelPart {
                vbuf: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("gltf_vb"),
                    contents: bytemuck::cast_slice::<Vertex3d, u8>(&cp.base_vertices),
                    usage: wgpu::BufferUsages::VERTEX,
                }),
                ibuf: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("gltf_ib"),
                    contents: bytemuck::cast_slice(&cp.indices),
                    usage: wgpu::BufferUsages::INDEX,
                }),
                local_aabb: cp.local_aabb,
                indices: cp.indices,
                base_vertices: cp.base_vertices,
                morph_targets: cp.morph_targets,
                joints: cp.joints,
                weights: cp.weights,
                default_weights: cp.default_weights,
                node_index: cp.node_index,
                skin_index: cp.skin_index,
                local: cp.local,
                material,
            });
        }
    }
    if parts.is_empty() {
        return fail(diags, "asset_decode_failed", format!("`{shown}` contains no triangle meshes"));
    }
    Some(LoadedModel {
        parts,
        nodes,
        root_nodes,
        animations,
        skins,
    })
}

fn mat4_trs_quat(t: [f32; 3], q: [f32; 4], s: [f32; 3]) -> M4 {
    let ql = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    let [x, y, z, w] = if ql > 1e-6 {
        [q[0] / ql, q[1] / ql, q[2] / ql, q[3] / ql]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    };
    let (x2, y2, z2) = (x + x, y + y, z + z);
    let (xx, xy, xz) = (x * x2, x * y2, x * z2);
    let (yy, yz, zz) = (y * y2, y * z2, z * z2);
    let (wx, wy, wz) = (w * x2, w * y2, w * z2);
    [
        [(1.0 - (yy + zz)) * s[0], (xy + wz) * s[0], (xz - wy) * s[0], 0.0],
        [(xy - wz) * s[1], (1.0 - (xx + zz)) * s[1], (yz + wx) * s[1], 0.0],
        [(xz + wy) * s[2], (yz - wx) * s[2], (1.0 - (xx + yy)) * s[2], 0.0],
        [t[0], t[1], t[2], 1.0],
    ]
}

fn slerp_quat(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    let mut dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    let mut b = b;
    if dot < 0.0 {
        dot = -dot;
        b = [-b[0], -b[1], -b[2], -b[3]];
    }
    let out = if dot > 0.9995 {
        [
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t,
            a[3] + (b[3] - a[3]) * t,
        ]
    } else {
        let theta0 = dot.clamp(-1.0, 1.0).acos();
        let theta = theta0 * t;
        let sin_theta = theta.sin();
        let sin_theta0 = theta0.sin().max(1e-6);
        let s0 = theta.cos() - dot * sin_theta / sin_theta0;
        let s1 = sin_theta / sin_theta0;
        [
            s0 * a[0] + s1 * b[0],
            s0 * a[1] + s1 * b[1],
            s0 * a[2] + s1 * b[2],
            s0 * a[3] + s1 * b[3],
        ]
    };
    let len = (out[0] * out[0] + out[1] * out[1] + out[2] * out[2] + out[3] * out[3]).sqrt();
    if len > 1e-6 {
        [out[0] / len, out[1] / len, out[2] / len, out[3] / len]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    }
}

fn keyframe_interval(inputs: &[f32], t: f32) -> (usize, usize, f32, f32) {
    if inputs.len() <= 1 || !t.is_finite() || !inputs[0].is_finite() || t <= inputs[0] {
        return (0, 0, 0.0, 0.0);
    }
    let last = inputs.len() - 1;
    if !inputs[last].is_finite() || t >= inputs[last] {
        return (last, last, 0.0, 0.0);
    }
    let idx = inputs.partition_point(|&v| v <= t).saturating_sub(1).min(last - 1);
    if !inputs[idx].is_finite() || !inputs[idx + 1].is_finite() {
        return (idx, idx, 0.0, 0.0);
    }
    let dt = (inputs[idx + 1] - inputs[idx]).max(1e-6);
    let u = ((t - inputs[idx]) / dt).clamp(0.0, 1.0);
    (idx, idx + 1, u, dt)
}

fn hermite(p0: f32, m0: f32, p1: f32, m1: f32, u: f32, dt: f32) -> f32 {
    let u2 = u * u;
    let u3 = u2 * u;
    (2.0 * u3 - 3.0 * u2 + 1.0) * p0
        + (u3 - 2.0 * u2 + u) * dt * m0
        + (-2.0 * u3 + 3.0 * u2) * p1
        + (u3 - u2) * dt * m1
}

fn sample_vec3(vals: &[[f32; 3]], interp: AnimInterp, i0: usize, i1: usize, u: f32, dt: f32) -> [f32; 3] {
    match interp {
        AnimInterp::Step => vals[i0],
        AnimInterp::Linear => {
            let (a, b) = (vals[i0], vals[i1]);
            [
                a[0] + (b[0] - a[0]) * u,
                a[1] + (b[1] - a[1]) * u,
                a[2] + (b[2] - a[2]) * u,
            ]
        }
        AnimInterp::CubicSpline => {
            if vals.len() >= (i1 + 1) * 3 {
                let p0 = vals[i0 * 3 + 1];
                let out0 = vals[i0 * 3 + 2];
                let in1 = vals[i1 * 3];
                let p1 = vals[i1 * 3 + 1];
                if i0 == i1 {
                    return p0;
                }
                [
                    hermite(p0[0], out0[0], p1[0], in1[0], u, dt),
                    hermite(p0[1], out0[1], p1[1], in1[1], u, dt),
                    hermite(p0[2], out0[2], p1[2], in1[2], u, dt),
                ]
            } else {
                vals[i0]
            }
        }
    }
}

fn sample_quat(vals: &[[f32; 4]], interp: AnimInterp, i0: usize, i1: usize, u: f32, dt: f32) -> [f32; 4] {
    match interp {
        AnimInterp::Step => vals[i0],
        AnimInterp::Linear => {
            if i0 == i1 {
                vals[i0]
            } else {
                slerp_quat(vals[i0], vals[i1], u)
            }
        }
        AnimInterp::CubicSpline => {
            if vals.len() >= (i1 + 1) * 3 {
                let p0 = vals[i0 * 3 + 1];
                let out0 = vals[i0 * 3 + 2];
                let in1 = vals[i1 * 3];
                let p1 = vals[i1 * 3 + 1];
                if i0 == i1 {
                    return p0;
                }
                let q = [
                    hermite(p0[0], out0[0], p1[0], in1[0], u, dt),
                    hermite(p0[1], out0[1], p1[1], in1[1], u, dt),
                    hermite(p0[2], out0[2], p1[2], in1[2], u, dt),
                    hermite(p0[3], out0[3], p1[3], in1[3], u, dt),
                ];
                let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
                if len > 1e-6 {
                    [q[0] / len, q[1] / len, q[2] / len, q[3] / len]
                } else {
                    [0.0, 0.0, 0.0, 1.0]
                }
            } else {
                vals[i0]
            }
        }
    }
}

fn select_animation<'a>(animations: &'a [GltfAnimation], clip: Option<&str>) -> Option<&'a GltfAnimation> {
    if animations.is_empty() {
        return None;
    }
    match clip {
        None | Some("") | Some("*") => animations.first(),
        Some(sel) => {
            if let Some(a) = animations.iter().find(|a| a.name.as_deref() == Some(sel)) {
                return Some(a);
            }
            if let Ok(idx) = sel.parse::<usize>() {
                return animations.get(idx);
            }
            animations.first()
        }
    }
}

/// Evaluates glTF node transforms, morph weights, and skin matrices at `time_s`.
pub(crate) fn evaluate_model_pose(
    model: &LoadedModel,
    clip: Option<&str>,
    time_s: f32,
    speed: f32,
    looping: bool,
) -> EvaluatedPose {
    evaluate_rig_pose(&model.nodes, &model.root_nodes, &model.animations, &model.skins, clip, time_s, speed, looping)
}

pub(crate) fn evaluate_cpu_pose(
    model: &CpuModel,
    clip: Option<&str>,
    time_s: f32,
    speed: f32,
    looping: bool,
) -> EvaluatedPose {
    evaluate_rig_pose(&model.nodes, &model.root_nodes, &model.animations, &model.skins, clip, time_s, speed, looping)
}

fn evaluate_rig_pose(
    nodes: &[GltfNode],
    root_nodes: &[usize],
    animations: &[GltfAnimation],
    skins: &[GltfSkin],
    clip: Option<&str>,
    time_s: f32,
    speed: f32,
    looping: bool,
) -> EvaluatedPose {
    let mut local_nodes = nodes.to_vec();
    if let Some(anim) = select_animation(animations, clip) {
        let t_scaled = if time_s.is_finite() && speed.is_finite() { time_s * speed } else { 0.0 };
        let anim_t = if anim.duration <= 1e-6 {
            0.0
        } else if looping {
            t_scaled.rem_euclid(anim.duration)
        } else {
            t_scaled.clamp(0.0, anim.duration)
        };
        for ch in &anim.channels {
            let Some(node) = local_nodes.get_mut(ch.node_index) else { continue };
            let (i0, i1, u, dt) = keyframe_interval(&ch.inputs, anim_t);
            match &ch.outputs {
                AnimOutputs::Translation(v) if !v.is_empty() => {
                    node.translation = sample_vec3(v, ch.interp, i0.min(v.len() - 1), i1.min(v.len() - 1), u, dt);
                }
                AnimOutputs::Rotation(v) if !v.is_empty() => {
                    node.rotation = sample_quat(v, ch.interp, i0.min(v.len() - 1), i1.min(v.len() - 1), u, dt);
                }
                AnimOutputs::Scale(v) if !v.is_empty() => {
                    node.scale = sample_vec3(v, ch.interp, i0.min(v.len() - 1), i1.min(v.len() - 1), u, dt);
                }
                AnimOutputs::Weights(v) if !v.is_empty() => {
                    let keys = ch.inputs.len().max(1);
                    let stride = match ch.interp {
                        AnimInterp::CubicSpline => v.len() / (keys * 3),
                        _ => v.len() / keys,
                    };
                    if stride > 0 {
                        let mut out_w = vec![0.0f32; stride];
                        for k in 0..stride {
                            out_w[k] = match ch.interp {
                                AnimInterp::Step => v[i0 * stride + k],
                                AnimInterp::Linear => {
                                    let a = v[i0 * stride + k];
                                    let b = v[i1 * stride + k];
                                    a + (b - a) * u
                                }
                                AnimInterp::CubicSpline => {
                                    let p0 = v[(i0 * 3 + 1) * stride + k];
                                    if i0 == i1 {
                                        p0
                                    } else {
                                        let out0 = v[(i0 * 3 + 2) * stride + k];
                                        let in1 = v[(i1 * 3) * stride + k];
                                        let p1 = v[(i1 * 3 + 1) * stride + k];
                                        hermite(p0, out0, p1, in1, u, dt)
                                    }
                                }
                            };
                        }
                        node.mesh_weights = out_w;
                    }
                }
                _ => {}
            }
        }
    }

    let mut node_worlds = vec![IDENTITY; local_nodes.len()];
    let mut stack: Vec<(usize, M4)> = root_nodes.iter().map(|&r| (r, IDENTITY)).collect();
    while let Some((idx, parent)) = stack.pop() {
        let Some(nd) = local_nodes.get(idx) else { continue };
        let w = mat4_mul(&parent, &mat4_trs_quat(nd.translation, nd.rotation, nd.scale));
        node_worlds[idx] = w;
        for &child in &nd.children {
            stack.push((child, w));
        }
    }

    let skin_matrices = skins
        .iter()
        .map(|skin| {
            skin.joints
                .iter()
                .enumerate()
                .map(|(ji, &joint_node)| {
                    let jw = node_worlds.get(joint_node).copied().unwrap_or(IDENTITY);
                    let ibm = skin.inverse_bind_matrices.get(ji).copied().unwrap_or(IDENTITY);
                    mat4_mul(&jw, &ibm)
                })
                .collect()
        })
        .collect();

    let node_weights = local_nodes.into_iter().map(|n| n.mesh_weights).collect();
    EvaluatedPose {
        node_worlds,
        node_weights,
        skin_matrices,
    }
}

/// Applies glTF morph target deltas + linear-blend skeletal skinning into `out` in `part`'s local mesh space.
pub(crate) fn deform_part_vertices(
    part: &ModelPart,
    pose: &EvaluatedPose,
    morph_override: &[f32],
    out: &mut Vec<Vertex3d>,
) {
    deform_raw_vertices(
        &part.base_vertices,
        &part.morph_targets,
        &part.default_weights,
        part.node_index,
        part.skin_index,
        part.joints.as_deref(),
        part.weights.as_deref(),
        pose,
        morph_override,
        out,
    );
}

pub(crate) fn deform_cpu_part_vertices(
    part: &CpuModelPart,
    pose: &EvaluatedPose,
    morph_override: &[f32],
    out: &mut Vec<Vertex3d>,
) {
    deform_raw_vertices(
        &part.base_vertices,
        &part.morph_targets,
        &part.default_weights,
        part.node_index,
        part.skin_index,
        part.joints.as_deref(),
        part.weights.as_deref(),
        pose,
        morph_override,
        out,
    );
}

#[allow(clippy::too_many_arguments)]
fn deform_raw_vertices(
    base_vertices: &[Vertex3d],
    morph_targets: &[MorphTargetData],
    default_weights: &[f32],
    node_index: usize,
    skin_index: Option<usize>,
    joints: Option<&[[u16; 4]]>,
    jweights: Option<&[[f32; 4]]>,
    pose: &EvaluatedPose,
    morph_override: &[f32],
    out: &mut Vec<Vertex3d>,
) {
    out.clear();
    out.extend_from_slice(base_vertices);

    let weights: &[f32] = if !morph_override.is_empty() {
        morph_override
    } else if let Some(nw) = pose.node_weights.get(node_index).filter(|w| !w.is_empty()) {
        nw.as_slice()
    } else {
        default_weights
    };

    if !morph_targets.is_empty() && !weights.is_empty() {
        for (ti, mt) in morph_targets.iter().enumerate() {
            let w = weights.get(ti).copied().unwrap_or(0.0);
            if w.abs() < 1e-6 {
                continue;
            }
            for (vi, v) in out.iter_mut().enumerate() {
                if let Some(dp) = mt.positions.get(vi) {
                    v.position[0] += dp[0] * w;
                    v.position[1] += dp[1] * w;
                    v.position[2] += dp[2] * w;
                }
                if let Some(dn) = mt.normals.get(vi) {
                    v.normal[0] += dn[0] * w;
                    v.normal[1] += dn[1] * w;
                    v.normal[2] += dn[2] * w;
                }
                if let Some(dt) = mt.tangents.get(vi) {
                    v.tangent[0] += dt[0] * w;
                    v.tangent[1] += dt[1] * w;
                    v.tangent[2] += dt[2] * w;
                }
            }
        }
        for v in out.iter_mut() {
            v.normal = norm3(v.normal);
            let t = norm3([v.tangent[0], v.tangent[1], v.tangent[2]]);
            v.tangent[0] = t[0];
            v.tangent[1] = t[1];
            v.tangent[2] = t[2];
        }
    }

    if let (Some(si), Some(joints), Some(jweights)) = (skin_index, joints, jweights)
        && let Some(raw_skin) = pose.skin_matrices.get(si)
    {
        let mesh_inv = pose
            .node_worlds
            .get(node_index)
            .map(mat4_inverse)
            .unwrap_or(IDENTITY);
        let local_joints: Vec<M4> = raw_skin.iter().map(|m| mat4_mul(&mesh_inv, m)).collect();
        for (vi, v) in out.iter_mut().enumerate() {
            let Some(&js) = joints.get(vi) else { continue };
            let Some(&ws) = jweights.get(vi) else { continue };
            let wsum = ws[0] + ws[1] + ws[2] + ws[3];
            if wsum < 1e-6 {
                continue;
            }
            let mut m = [[0.0f32; 4]; 4];
            for k in 0..4 {
                let wk = ws[k] / wsum;
                if wk == 0.0 {
                    continue;
                }
                let jm = local_joints.get(js[k] as usize).copied().unwrap_or(IDENTITY);
                for c in 0..4 {
                    for r in 0..4 {
                        m[c][r] += jm[c][r] * wk;
                    }
                }
            }
            v.position = transform_point(&m, v.position);
            let nm = normal_matrix(&m);
            let n = [
                nm[0][0] * v.normal[0] + nm[1][0] * v.normal[1] + nm[2][0] * v.normal[2],
                nm[0][1] * v.normal[0] + nm[1][1] * v.normal[1] + nm[2][1] * v.normal[2],
                nm[0][2] * v.normal[0] + nm[1][2] * v.normal[1] + nm[2][2] * v.normal[2],
            ];
            v.normal = norm3(n);
            let t = [
                m[0][0] * v.tangent[0] + m[1][0] * v.tangent[1] + m[2][0] * v.tangent[2],
                m[0][1] * v.tangent[0] + m[1][1] * v.tangent[1] + m[2][1] * v.tangent[2],
                m[0][2] * v.tangent[0] + m[1][2] * v.tangent[1] + m[2][2] * v.tangent[2],
            ];
            let tn = norm3(t);
            v.tangent[0] = tn[0];
            v.tangent[1] = tn[1];
            v.tangent[2] = tn[2];
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::tests::{gpu, px};
    use lightitup_protocol::{Camera3dSpec, Mesh3dSpec, Scene3dSpec, ToneMapping};
    use serde_json::json;
    use std::path::{Path, PathBuf};

    /// One red triangle facing +Z covering the view center. Returns (json, bin).
    pub(crate) fn triangle_gltf(extra: serde_json::Value, buffer_uri: Option<&str>) -> (serde_json::Value, Vec<u8>) {
        let mut bin = Vec::new();
        for v in [[-1.0f32, -1.0, 0.0], [1.0, -1.0, 0.0], [0.0, 1.0, 0.0]] {
            for c in v {
                bin.extend(c.to_le_bytes());
            }
        }
        for i in [0u16, 1, 2] {
            bin.extend(i.to_le_bytes());
        }
        bin.extend([0u8, 0]);
        let mut buffer = json!({ "byteLength": bin.len() });
        if let Some(u) = buffer_uri {
            buffer["uri"] = json!(u);
        }
        let mut doc = json!({
            "asset": { "version": "2.0" },
            "scene": 0,
            "scenes": [{ "nodes": [0] }],
            "nodes": [{ "mesh": 0 }],
            "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0 }, "indices": 1, "material": 0 }] }],
            "materials": [{ "pbrMetallicRoughness": { "baseColorFactor": [1.0, 0.0, 0.0, 1.0], "metallicFactor": 0.0, "roughnessFactor": 1.0 } }],
            "buffers": [buffer],
            "bufferViews": [
                { "buffer": 0, "byteOffset": 0, "byteLength": 36 },
                { "buffer": 0, "byteOffset": 36, "byteLength": 6 }
            ],
            "accessors": [
                { "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3", "min": [-1.0, -1.0, 0.0], "max": [1.0, 1.0, 0.0] },
                { "bufferView": 1, "componentType": 5123, "count": 3, "type": "SCALAR" }
            ]
        });
        if let (Some(d), Some(e)) = (doc.as_object_mut(), extra.as_object()) {
            for (k, v) in e {
                d.insert(k.clone(), v.clone());
            }
        }
        (doc, bin)
    }

    pub(crate) fn glb(doc: &serde_json::Value, bin: &[u8]) -> Vec<u8> {
        let mut j = serde_json::to_vec(doc).unwrap();
        while j.len() % 4 != 0 {
            j.push(b' ');
        }
        let mut b = bin.to_vec();
        while b.len() % 4 != 0 {
            b.push(0);
        }
        let total = 12 + 8 + j.len() + 8 + b.len();
        let mut out = Vec::new();
        out.extend(b"glTF");
        out.extend(2u32.to_le_bytes());
        out.extend((total as u32).to_le_bytes());
        out.extend((j.len() as u32).to_le_bytes());
        out.extend(b"JSON");
        out.extend(j);
        out.extend((b.len() as u32).to_le_bytes());
        out.extend(b"BIN\0");
        out.extend(b);
        out
    }

    pub(crate) fn assets_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("liup-gltf-{tag}-{}", std::process::id())).join("assets");
        std::fs::create_dir_all(d.join("models")).unwrap();
        d
    }

    fn scene_with(model: &Path) -> Scene3dSpec {
        Scene3dSpec {
            camera: Camera3dSpec { position: [0.0, 0.0, 3.0], fov_deg: 40.0, ..Default::default() },
            ambient_intensity: std::f32::consts::PI,
            meshes: vec![
                Mesh3dSpec { primitive: "model".into(), model: Some(model.to_string_lossy().into()), ..Default::default() },
                Mesh3dSpec { primitive: "box".into(), position: [0.6, 0.6, 0.0], scale: [0.3; 3], color: "#00ff00".into(), ..Default::default() },
            ],
            tone_mapping: ToneMapping::None,
            ..Default::default()
        }
    }

    fn is_red(p: [u8; 4]) -> bool {
        p[2] > 200 && p[1] < 30 && p[0] < 30
    }

    #[test]
    fn loads_glb_triangle_with_base_color() {
        let Some(mut r) = gpu() else { return };
        let dir = assets_dir("glb");
        let (doc, bin) = triangle_gltf(json!({}), None);
        let p = dir.join("tri.glb");
        std::fs::write(&p, glb(&doc, &bin)).unwrap();
        let out = r.render_scene(&scene_with(&p), 64, 64).unwrap();
        assert!(super::super::tests::noisy(&out.diagnostics).is_empty(), "{:?}", out.diagnostics);
        assert!(is_red(px(&out.bgra, 64, 32, 36)), "{:?}", px(&out.bgra, 64, 32, 36));
    }

    #[test]
    fn loads_gltf_with_external_bin() {
        let Some(mut r) = gpu() else { return };
        let dir = assets_dir("ext");
        let (doc, bin) = triangle_gltf(json!({}), Some("tri%20data.bin"));
        std::fs::write(dir.join("models").join("tri data.bin"), &bin).unwrap();
        let p = dir.join("models").join("tri.gltf");
        std::fs::write(&p, serde_json::to_vec(&doc).unwrap()).unwrap();
        let out = r.render_scene(&scene_with(&p), 64, 64).unwrap();
        assert!(super::super::tests::noisy(&out.diagnostics).is_empty(), "{:?}", out.diagnostics);
        assert!(is_red(px(&out.bgra, 64, 32, 36)));
    }

    #[test]
    fn rejects_bin_escaping_bundle() {
        let Some(mut r) = gpu() else { return };
        let dir = assets_dir("escape");
        let (doc, bin) = triangle_gltf(json!({}), Some("../../secret.bin"));
        std::fs::write(dir.parent().unwrap().join("secret.bin"), &bin).unwrap(); // exactly where ../../ points
        let p = dir.join("models").join("tri.gltf");
        std::fs::write(&p, serde_json::to_vec(&doc).unwrap()).unwrap();
        let out = r.render_scene(&scene_with(&p), 64, 64).unwrap();
        let d = out.diagnostics.iter().find(|d| d.code == "asset_path_rejected").expect("rejected");
        assert_eq!(d.source.as_deref(), Some("mesh:0.model"));
        assert!(!is_red(px(&out.bgra, 64, 32, 36)), "model must be skipped");
    }

    #[test]
    fn truncated_glb_diagnoses_and_scene_renders() {
        let Some(mut r) = gpu() else { return };
        let dir = assets_dir("trunc");
        let (doc, bin) = triangle_gltf(json!({}), None);
        let mut bytes = glb(&doc, &bin);
        bytes.truncate(bytes.len() - 20);
        let p = dir.join("bad.glb");
        std::fs::write(&p, bytes).unwrap();
        let out = r.render_scene(&scene_with(&p), 64, 64).unwrap();
        assert!(out.diagnostics.iter().any(|d| d.code == "asset_decode_failed"), "{:?}", out.diagnostics);
        let green = px(&out.bgra, 64, 49, 14);
        assert!(green[1] > 150, "other meshes still render: {green:?}");
    }

    #[test]
    fn ignored_features_warn() {
        let Some(mut r) = gpu() else { return };
        let dir = assets_dir("cam");
        let (doc, bin) = triangle_gltf(json!({ "cameras": [{ "type": "perspective", "perspective": { "yfov": 0.8, "znear": 0.1 } }] }), None);
        let p = dir.join("cam.glb");
        std::fs::write(&p, glb(&doc, &bin)).unwrap();
        let out = r.render_scene(&scene_with(&p), 32, 32).unwrap();
        let d = out.diagnostics.iter().find(|d| d.code == "gltf_feature_ignored").expect("warning");
        assert!(d.message.contains("cameras"), "{}", d.message);
    }

    #[test]
    fn draco_required_is_error() {
        let Some(mut r) = gpu() else { return };
        let dir = assets_dir("draco");
        let ext = json!({ "extensionsUsed": ["KHR_draco_mesh_compression"], "extensionsRequired": ["KHR_draco_mesh_compression"] });
        let (doc, bin) = triangle_gltf(ext, None);
        let p = dir.join("draco.glb");
        std::fs::write(&p, glb(&doc, &bin)).unwrap();
        let out = r.render_scene(&scene_with(&p), 32, 32).unwrap();
        let d = out.diagnostics.iter().find(|d| d.code == "gltf_unsupported_extension").expect("error");
        assert!(d.message.contains("KHR_draco_mesh_compression"));
    }

    #[test]
    fn mesh_material_props_do_not_override_gltf_materials() {
        let Some(mut r) = gpu() else { return };
        let dir = assets_dir("override");
        let (doc, bin) = triangle_gltf(json!({}), None);
        let p = dir.join("tri.glb");
        std::fs::write(&p, glb(&doc, &bin)).unwrap();
        let mut s = scene_with(&p);
        s.meshes[0].color = "#0000ff".into();
        let out = r.render_scene(&s, 64, 64).unwrap();
        assert!(is_red(px(&out.bgra, 64, 32, 36)));
    }

    #[test]
    fn gltf_node_animation_translates_mesh() {
        let Some(mut r) = gpu() else { return };
        let dir = assets_dir("anim_node");
        let (mut doc, mut bin) = triangle_gltf(json!({}), None);
        let t_off = bin.len();
        for v in [0.0f32, 0.5] {
            bin.extend(v.to_le_bytes());
        }
        let v_off = bin.len();
        for v in [0.0f32, 0.0, 0.0, 2.0, 0.0, 0.0] {
            bin.extend(v.to_le_bytes());
        }
        doc["buffers"][0]["byteLength"] = json!(bin.len());
        doc["bufferViews"].as_array_mut().unwrap().push(json!({ "buffer": 0, "byteOffset": t_off, "byteLength": 8 }));
        doc["bufferViews"].as_array_mut().unwrap().push(json!({ "buffer": 0, "byteOffset": v_off, "byteLength": 24 }));
        doc["accessors"].as_array_mut().unwrap().push(json!({ "bufferView": 2, "componentType": 5126, "count": 2, "type": "SCALAR", "min": [0.0], "max": [0.5] }));
        doc["accessors"].as_array_mut().unwrap().push(json!({ "bufferView": 3, "componentType": 5126, "count": 2, "type": "VEC3" }));
        doc["animations"] = json!([{
            "name": "slide",
            "channels": [{ "sampler": 0, "target": { "node": 0, "path": "translation" } }],
            "samplers": [{ "input": 2, "interpolation": "LINEAR", "output": 3 }]
        }]);
        let p = dir.join("slide.glb");
        std::fs::write(&p, glb(&doc, &bin)).unwrap();

        let mut s = scene_with(&p);
        s.meshes[0].animation = Some("slide".into());
        s.meshes[0].animation_time = Some(0.0);
        let out0 = r.render_scene(&s, 64, 64).unwrap();
        assert!(!out0.diagnostics.iter().any(|d| d.code == "gltf_feature_ignored"), "{:?}", out0.diagnostics);
        assert!(is_red(px(&out0.bgra, 64, 32, 36)), "at t=0 triangle covers center");

        s.meshes[0].animation_time = Some(0.45);
        let out1 = r.render_scene(&s, 64, 64).unwrap();
        assert!(!is_red(px(&out1.bgra, 64, 32, 36)), "at t=0.45 triangle slides off center");
    }

    #[test]
    fn gltf_skeletal_skinning_deforms_vertices() {
        let Some(mut r) = gpu() else { return };
        let dir = assets_dir("skin");
        let (mut doc, mut bin) = triangle_gltf(json!({}), None);
        // bin is 44 bytes (4-byte aligned from triangle_gltf's +2 padding). Append JOINTS_0 (VEC4 UNSIGNED_SHORT), WEIGHTS_0, times, translations.
        while bin.len() % 4 != 0 {
            bin.push(0);
        }
        let j_off = bin.len();
        for _ in 0..3 {
            for u in [0u16, 0, 0, 0] {
                bin.extend(u.to_le_bytes());
            }
        }
        let w_off = bin.len();
        for _ in 0..3 {
            for f in [1.0f32, 0.0, 0.0, 0.0] {
                bin.extend(f.to_le_bytes());
            }
        }
        let t_off = bin.len();
        for f in [0.0f32, 0.5] {
            bin.extend(f.to_le_bytes());
        }
        let tv_off = bin.len();
        for f in [0.0f32, 0.0, 0.0, 2.0, 0.0, 0.0] {
            bin.extend(f.to_le_bytes());
        }
        doc["buffers"][0]["byteLength"] = json!(bin.len());
        doc["bufferViews"].as_array_mut().unwrap().extend([
            json!({ "buffer": 0, "byteOffset": j_off, "byteLength": 24 }),
            json!({ "buffer": 0, "byteOffset": w_off, "byteLength": 48 }),
            json!({ "buffer": 0, "byteOffset": t_off, "byteLength": 8 }),
            json!({ "buffer": 0, "byteOffset": tv_off, "byteLength": 24 }),
        ]);
        doc["accessors"].as_array_mut().unwrap().extend([
            json!({ "bufferView": 2, "componentType": 5123, "count": 3, "type": "VEC4" }),
            json!({ "bufferView": 3, "componentType": 5126, "count": 3, "type": "VEC4" }),
            json!({ "bufferView": 4, "componentType": 5126, "count": 2, "type": "SCALAR", "min": [0.0], "max": [0.5] }),
            json!({ "bufferView": 5, "componentType": 5126, "count": 2, "type": "VEC3" }),
        ]);
        doc["scenes"] = json!([{ "nodes": [0, 1] }]);
        doc["nodes"] = json!([{ "mesh": 0, "skin": 0 }, {}]);
        doc["skins"] = json!([{ "joints": [1] }]);
        doc["meshes"][0]["primitives"][0]["attributes"]["JOINTS_0"] = json!(2);
        doc["meshes"][0]["primitives"][0]["attributes"]["WEIGHTS_0"] = json!(3);
        doc["animations"] = json!([{
            "name": "bone",
            "channels": [{ "sampler": 0, "target": { "node": 1, "path": "translation" } }],
            "samplers": [{ "input": 4, "interpolation": "LINEAR", "output": 5 }]
        }]);
        let p = dir.join("skinned.glb");
        std::fs::write(&p, glb(&doc, &bin)).unwrap();

        let mut s = scene_with(&p);
        s.meshes[0].animation = Some("bone".into());
        s.meshes[0].animation_time = Some(0.0);
        let out0 = r.render_scene(&s, 64, 64).unwrap();
        assert!(!out0.diagnostics.iter().any(|d| d.code == "gltf_feature_ignored"), "{:?}", out0.diagnostics);
        assert!(is_red(px(&out0.bgra, 64, 32, 36)));

        s.meshes[0].animation_time = Some(0.45);
        let out1 = r.render_scene(&s, 64, 64).unwrap();
        assert!(!is_red(px(&out1.bgra, 64, 32, 36)), "skinned mesh must translate with joint");
    }

    #[test]
    fn gltf_morph_target_deforms_positions() {
        let Some(mut r) = gpu() else { return };
        let dir = assets_dir("morph");
        let (mut doc, mut bin) = triangle_gltf(json!({}), None);
        let m_off = bin.len();
        for _ in 0..3 {
            for f in [2.0f32, 0.0, 0.0] {
                bin.extend(f.to_le_bytes());
            }
        }
        doc["buffers"][0]["byteLength"] = json!(bin.len());
        doc["bufferViews"].as_array_mut().unwrap().push(json!({ "buffer": 0, "byteOffset": m_off, "byteLength": 36 }));
        doc["accessors"].as_array_mut().unwrap().push(json!({ "bufferView": 2, "componentType": 5126, "count": 3, "type": "VEC3" }));
        doc["meshes"][0]["primitives"][0]["targets"] = json!([{ "POSITION": 2 }]);
        let p = dir.join("morph.glb");
        std::fs::write(&p, glb(&doc, &bin)).unwrap();

        let mut s = scene_with(&p);
        let out0 = r.render_scene(&s, 64, 64).unwrap();
        assert!(is_red(px(&out0.bgra, 64, 32, 36)));

        s.meshes[0].morph_weights = vec![1.0];
        let out1 = r.render_scene(&s, 64, 64).unwrap();
        assert!(!is_red(px(&out1.bgra, 64, 32, 36)), "morph weight=1.0 must displace triangle");
    }

    mod prop_tests {
        use super::super::*;
        use proptest::prelude::*;

        fn cfg() -> ProptestConfig {
            ProptestConfig {
                cases: 192,
                failure_persistence: None,
                ..ProptestConfig::default()
            }
        }

        fn time_edge() -> impl Strategy<Value = f32> {
            prop_oneof![
                Just(0.0f32),
                Just(-5.0f32),
                Just(1e6f32),
                Just(f32::NAN),
                -2.0f32..=5.0,
            ]
        }

        proptest! {
            #![proptest_config(cfg())]

            #[test]
            fn keyframe_interval_in_bounds_and_normalized(
                mut inputs in prop::collection::vec(-10.0f32..=10.0, 0..=16),
                t in time_edge(),
            ) {
                inputs.sort_by(f32::total_cmp);
                let (i0, i1, u, dt) = keyframe_interval(&inputs, t);
                if !inputs.is_empty() {
                    prop_assert!(i0 < inputs.len() && i1 < inputs.len());
                } else {
                    prop_assert_eq!((i0, i1), (0, 0));
                }
                prop_assert!(u.is_finite() && (0.0..=1.0).contains(&u), "u={u}");
                prop_assert!(dt.is_finite() && dt >= 0.0, "dt={dt}");
            }

            #[test]
            fn slerp_quat_unit_length_and_endpoints(
                qa in [-10.0f32..=10.0, -10.0f32..=10.0, -10.0f32..=10.0, -10.0f32..=10.0],
                qb in [-10.0f32..=10.0, -10.0f32..=10.0, -10.0f32..=10.0, -10.0f32..=10.0],
                t in 0.0f32..=1.0,
            ) {
                let la = (qa[0]*qa[0] + qa[1]*qa[1] + qa[2]*qa[2] + qa[3]*qa[3]).sqrt();
                let lb = (qb[0]*qb[0] + qb[1]*qb[1] + qb[2]*qb[2] + qb[3]*qb[3]).sqrt();
                prop_assume!(la > 1e-3 && lb > 1e-3);
                let a = [qa[0] / la, qa[1] / la, qa[2] / la, qa[3] / la];
                let b = [qb[0] / lb, qb[1] / lb, qb[2] / lb, qb[3] / lb];
                let q = slerp_quat(a, b, t);
                let l = (q[0]*q[0] + q[1]*q[1] + q[2]*q[2] + q[3]*q[3]).sqrt();
                prop_assert!(l.is_finite() && (l - 1.0).abs() < 1e-3, "len={l}");
                let q0 = slerp_quat(a, b, 0.0);
                let dot0 = (q0[0]*a[0] + q0[1]*a[1] + q0[2]*a[2] + q0[3]*a[3]).abs();
                prop_assert!(dot0 > 0.999, "t=0 endpoint mismatch: {dot0}");
                let q1 = slerp_quat(a, b, 1.0);
                let dot1 = (q1[0]*b[0] + q1[1]*b[1] + q1[2]*b[2] + q1[3]*b[3]).abs();
                prop_assert!(dot1 > 0.999, "t=1 endpoint mismatch: {dot1}");
            }

            #[test]
            fn evaluate_rig_pose_and_deform_never_panic(
                time_s in time_edge(),
                speed in -5.0f32..=5.0,
                looping in any::<bool>(),
                interp_idx in 0usize..3,
                morph_w in prop::collection::vec(-2.0f32..=2.0, 0..=3),
                joint_idx in 0u16..5,
                wsum in 0.0f32..=2.0,
            ) {
                let interp = match interp_idx {
                    0 => AnimInterp::Step,
                    1 => AnimInterp::Linear,
                    _ => AnimInterp::CubicSpline,
                };
                let model = CpuModel {
                    parts: vec![CpuModelPart {
                        indices: vec![0, 1, 2],
                        base_vertices: vec![
                            Vertex3d { position: [0.0, 0.0, 0.0], normal: [0.0, 0.0, 1.0], uv: [0.0, 0.0], tangent: [1.0, 0.0, 0.0, 1.0] },
                            Vertex3d { position: [1.0, 0.0, 0.0], normal: [0.0, 0.0, 1.0], uv: [1.0, 0.0], tangent: [1.0, 0.0, 0.0, 1.0] },
                            Vertex3d { position: [0.0, 1.0, 0.0], normal: [0.0, 0.0, 1.0], uv: [0.0, 1.0], tangent: [1.0, 0.0, 0.0, 1.0] },
                        ],
                        morph_targets: vec![MorphTargetData {
                            positions: vec![[0.5, 0.0, 0.0], [0.0, 0.5, 0.0]],
                            normals: Vec::new(),
                            tangents: Vec::new(),
                        }],
                        joints: Some(vec![[joint_idx, 1, 9, 0], [0, 1, 0, 0], [joint_idx, 0, 0, 0]]),
                        weights: Some(vec![[wsum, 0.5, 0.0, 0.0], [0.0; 4], [1.0, 0.0, 0.0, 0.0]]),
                        default_weights: vec![0.25],
                        node_index: 0,
                        skin_index: Some(0),
                        local: IDENTITY,
                        local_aabb: None,
                    }],
                    nodes: vec![
                        GltfNode { translation: [0.0; 3], rotation: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3], children: vec![1], mesh_weights: vec![] },
                        GltfNode { translation: [0.2, 0.0, 0.0], rotation: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3], children: vec![], mesh_weights: vec![] },
                    ],
                    root_nodes: vec![0],
                    animations: vec![GltfAnimation {
                        name: Some("anim".into()),
                        duration: 1.0,
                        channels: vec![
                            AnimChannel {
                                node_index: 1,
                                interp,
                                inputs: vec![0.0, 1.0],
                                outputs: AnimOutputs::Translation(vec![[0.0; 3], [1.0, 0.0, 0.0]]),
                            },
                            AnimChannel {
                                node_index: 0,
                                interp,
                                inputs: vec![0.0, 1.0],
                                outputs: AnimOutputs::Weights(vec![0.0, 1.0]),
                            },
                        ],
                    }],
                    skins: vec![GltfSkin { joints: vec![1], inverse_bind_matrices: vec![IDENTITY] }],
                };
                let pose = evaluate_cpu_pose(&model, None, time_s, speed, looping);
                let mut out = Vec::new();
                deform_cpu_part_vertices(&model.parts[0], &pose, &morph_w, &mut out);
                prop_assert_eq!(out.len(), 3);
                for v in &out {
                    prop_assert!(v.position.iter().chain(&v.normal).chain(&v.tangent).all(|x| x.is_finite()));
                }
            }
        }
    }
}

#[cfg(test)]
mod bend_conformance {
    use super::*;

    fn sorted_times() -> Vec<f32> {
        vec![-2.0, 0.0, 0.5, 2.0, 7.0]
    }

    #[test]
    fn keyframe_interval_stays_in_bounds_and_normalized() {
        let inputs = sorted_times();
        let mut probes = vec![-1e9f32, -2.0, -1.9, 0.0, 0.25, 2.0, 2.1, 1e9, f32::NAN, f32::INFINITY];
        probes.extend((0..=80).map(|v| v as f32));
        for &t in &probes {
            let (i0, i1, u, dt) = keyframe_interval(&inputs, t);
            assert!(i0 <= i1, "t={t}: {i0} > {i1}");
            assert!(i1 < inputs.len(), "t={t}: i1={i1}");
            assert!(u.is_finite() && (0.0..=1.0).contains(&u), "t={t}: u={u}");
            assert!(dt.is_finite() && dt >= 0.0, "t={t}: dt={dt}");
        }
        assert_eq!(keyframe_interval(&inputs, -10.0), (0, 0, 0.0, 0.0));
        assert_eq!(keyframe_interval(&inputs, 10.0), (4, 4, 0.0, 0.0));
        assert_eq!(keyframe_interval(&[], 1.0), (0, 0, 0.0, 0.0));
        assert_eq!(keyframe_interval(&[3.0], 1.0), (0, 0, 0.0, 0.0));
    }

    #[test]
    fn hermite_hits_its_endpoints_exactly() {
        let cases = [
            (1.0f32, 0.5f32, -2.0f32, 3.0f32, 0.25f32),
            (-4.0, 1.0, 8.0, -1.0, 2.0),
            (0.0, 0.0, 0.0, 0.0, 0.0),
        ];
        for (p0, m0, p1, m1, dt) in cases {
            assert_eq!(hermite(p0, m0, p1, m1, 0.0, dt), p0);
            assert_eq!(hermite(p0, m0, p1, m1, 1.0, dt), p1);
        }
    }

    fn qnorm(q: [f32; 4]) -> [f32; 4] {
        let l = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
        [q[0] / l, q[1] / l, q[2] / l, q[3] / l]
    }

    fn axis_quat(axis: [f32; 3], angle: f32) -> [f32; 4] {
        let s = (angle * 0.5).sin();
        qnorm([axis[0] * s, axis[1] * s, axis[2] * s, (angle * 0.5).cos()])
    }

    fn same_rotation(a: [f32; 4], b: [f32; 4]) -> bool {
        let d = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
        d.abs() > 1.0 - 1e-4
    }

    #[test]
    fn slerp_endpoints_and_antipodal_shortest_path() {
        let a = axis_quat([1.0, 2.0, -1.0], 0.7);
        let b = axis_quat([-2.0, 0.5, 3.0], 2.1);
        assert!(same_rotation(slerp_quat(a, b, 0.0), a));
        assert!(same_rotation(slerp_quat(a, b, 1.0), b));
        for t in [0.0f32, 0.1, 0.25, 0.5, 0.75, 0.9, 1.0] {
            let q1 = slerp_quat(a, b, t);
            let q2 = slerp_quat(a, [-b[0], -b[1], -b[2], -b[3]], t);
            assert!(same_rotation(q1, q2), "t={t}: {q1:?} vs {q2:?}");
            let l = (q1[0] * q1[0] + q1[1] * q1[1] + q1[2] * q1[2] + q1[3] * q1[3]).sqrt();
            assert!((l - 1.0).abs() < 1e-4);
        }
    }

    #[test]
    fn mat4_trs_quat_is_antipodal_invariant() {
        let q = axis_quat([0.3, -1.0, 2.0], 1.3);
        let nq = [-q[0], -q[1], -q[2], -q[3]];
        let m1 = mat4_trs_quat([1.0, 2.0, 3.0], q, [2.0, 3.0, 4.0]);
        let m2 = mat4_trs_quat([1.0, 2.0, 3.0], nq, [2.0, 3.0, 4.0]);
        assert_eq!(m1, m2);
    }

    fn one_node() -> GltfNode {
        GltfNode {
            translation: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            children: vec![],
            mesh_weights: vec![],
        }
    }

    fn one_translation_clip() -> GltfAnimation {
        GltfAnimation {
            name: None,
            duration: 1.0,
            channels: vec![AnimChannel {
                node_index: 0,
                interp: AnimInterp::Linear,
                inputs: vec![0.0, 1.0],
                outputs: AnimOutputs::Translation(vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]]),
            }],
        }
    }

    #[test]
    fn evaluate_rig_pose_is_finite_for_non_finite_time_or_speed() {
        let nodes = vec![one_node()];
        let anims = vec![one_translation_clip()];
        for time_s in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, 0.5] {
            for speed in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, 1.0, -1.0] {
                for looping in [false, true] {
                    let pose = evaluate_rig_pose(&nodes, &[0], &anims, &[], None, time_s, speed, looping);
                    for row in &pose.node_worlds[0] {
                        assert!(row.iter().all(|x| x.is_finite()), "time={time_s} speed={speed}");
                    }
                    assert!(pose.node_weights[0].iter().all(|x| x.is_finite()));
                }
            }
        }
    }

    #[test]
    fn non_finite_speed_samples_the_first_keyframe() {
        let nodes = vec![one_node()];
        let anims = vec![one_translation_clip()];
        for speed in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            for looping in [false, true] {
                let pose = evaluate_rig_pose(&nodes, &[0], &anims, &[], None, 0.75, speed, looping);
                assert_eq!(pose.node_worlds[0][3][0], 0.0, "speed={speed}");
            }
        }
    }
}
