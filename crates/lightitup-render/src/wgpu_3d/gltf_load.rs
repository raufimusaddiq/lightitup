//! Static glTF 2.0 (`.glb` / `.gltf`) → GPU-ready parts with PBR materials. External buffers and
//! images resolve relative to the model and must stay inside the widget's `assets/` folder.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use lightitup_protocol::{Diagnostic, Geometry3dSpec};
use wgpu::util::DeviceExt;

use super::camera::{Aabb, IDENTITY, M4, mat4_mul};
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

pub(crate) struct ModelPart {
    pub vbuf: wgpu::Buffer,
    pub ibuf: wgpu::Buffer,
    pub indices: Vec<u32>,
    pub local: M4,
    pub local_aabb: Option<Aabb>,
    pub material: Arc<ModelMaterial>,
}

pub(crate) struct LoadedModel {
    pub parts: Vec<ModelPart>,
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

pub(crate) fn load_model(device: &wgpu::Device, queue: &wgpu::Queue, uri: &str, diags: &mut Vec<Diagnostic>, source: &str) -> Option<LoadedModel> {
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
    if doc.animations().len() > 0 {
        ignored.push("animations");
    }
    if doc.skins().len() > 0 {
        ignored.push("skins");
    }
    if doc.meshes().any(|m| m.weights().is_some() || m.primitives().any(|p| p.morph_targets().len() > 0)) {
        ignored.push("morph targets");
    }
    if doc.cameras().len() > 0 {
        ignored.push("cameras");
    }
    if doc.extensions_used().any(|e| e == "KHR_lights_punctual") {
        ignored.push("KHR_lights_punctual");
    }
    if !ignored.is_empty() {
        diags.push(
            Diagnostic::warning("gltf_feature_ignored", format!("`{shown}`: {} are not used in v0.2.0 (static models)", ignored.join(", ")))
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
    let mut stack: Vec<(gltf::Node, M4)> = scene.nodes().map(|n| (n, IDENTITY)).collect();
    while let Some((node, parent)) = stack.pop() {
        let world = mat4_mul(&parent, &node.transform().matrix());
        for child in node.children() {
            stack.push((child, world));
        }
        let Some(mesh) = node.mesh() else { continue };
        for prim in mesh.primitives() {
            if prim.mode() != gltf::mesh::Mode::Triangles {
                continue;
            }
            let reader = prim.reader(|b| buffers.get(b.index()).map(Vec::as_slice));
            let Some(pos) = reader.read_positions() else { continue };
            let spec = Geometry3dSpec {
                positions: pos.flatten().collect(),
                normals: reader.read_normals().map(|n| n.flatten().collect()).unwrap_or_default(),
                uvs: reader.read_tex_coords(0).map(|t| t.into_f32().flatten().collect()).unwrap_or_default(),
                indices: reader.read_indices().map(|i| i.into_u32().collect()).unwrap_or_default(),
            };
            let mut gd = Vec::new();
            let Some(mut geo) = build_custom(&spec, &mut gd) else {
                diags.extend(gd.into_iter().map(|d| d.with_source(source)));
                continue;
            };
            if let Some(tangents) = reader.read_tangents() {
                for (v, t) in geo.vertices.iter_mut().zip(tangents) {
                    v.tangent = t;
                }
            }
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
                    contents: bytemuck::cast_slice::<Vertex3d, u8>(&geo.vertices),
                    usage: wgpu::BufferUsages::VERTEX,
                }),
                ibuf: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("gltf_ib"),
                    contents: bytemuck::cast_slice(&geo.indices),
                    usage: wgpu::BufferUsages::INDEX,
                }),
                local_aabb: Aabb::from_points(geo.vertices.iter().map(|v| v.position)),
                indices: geo.indices,
                local: world,
                material,
            });
        }
    }
    if parts.is_empty() {
        return fail(diags, "asset_decode_failed", format!("`{shown}` contains no triangle meshes"));
    }
    Some(LoadedModel { parts })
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
}
