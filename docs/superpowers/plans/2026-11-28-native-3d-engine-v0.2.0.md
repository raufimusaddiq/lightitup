# Native 3D Engine v0.2.0 (Static 3D) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Turn `wgpu_3d` into a correct, physically based, static native 3D renderer. It gets textures, WGSL surface hooks, shadows, IBL, post-processing, glTF, and diagnostics an agent can act on. There are no aesthetic presets.

**Architecture:** `wgpu_3d.rs` becomes a directory module `wgpu_3d/` with one file per responsibility (geometry, materials/hooks, textures, lights+shadows, IBL, post, glTF, diagnostics). Rendering goes linear HDR (`Rgba16Float`, 4× MSAA) → resolve → bloom → tonemap + sRGB encode + premultiply → `Bgra8Unorm` readback. That plugs into the existing D2D `Canvas3d` path unchanged. The JS recorder in `prelude.js` emits a fully declarative `Scene3dSpec`. Diagnostics flow from JS and from the renderer into the preview reports.

**Tech Stack:** Rust 2024, `wgpu` 30.0.2 (DX12), `naga` 30.0.2 (already in `Cargo.lock`, made a direct dep for WGSL validation), `gltf` crate (`default-features = false`), WIC (via `windows` crate) for PNG/JPG, a hand-written Radiance `.hdr` decoder, QuickJS prelude (`prelude.js`).

**Spec:** `docs/superpowers/specs/2026-11-28-native-3d-engine-design.md`

## Global Constraints

- No aesthetic presets. No hidden lights, tints, or default colors other than three.js `MeshStandardMaterial` defaults (`color` `#ffffff`, `roughness` 1, `metalness` 0). `ambientIntensity` defaults to 0.
- One render path, no legacy mode. v0.1.0 widgets must load and render without errors, but they may look different.
- Prop names and semantics follow three.js r155+: `rotation` is radians (XYZ Euler order), `rotationDeg` is degrees, `fov` is vertical degrees, light intensities are physical, and Lambert diffuse is `albedo/π`.
- `opacity < 1` turns on transparency automatically.
- 3D asset props accept only `asset://…` and `data:…` URIs. Anything else is rejected with an `asset_path_rejected` error diagnostic and is never read.
- Silent fallbacks are forbidden. Every unknown primitive, unknown prop, invalid color, failed asset, or failed WGSL emits a `Diagnostic`.
- Release `lightitup.exe` ≤ 15.4MB. Check with `(Get-Item target\release\lightitup.exe).Length -le 16148070`.
- Static frame at 440×240 with shadows + IBL + bloom: render + readback ≤ 8ms. The first prefilter of a new environment may take ≤ 150ms (RTX 4060, release).
- Texture ≤ 4096×4096. Lights ≤ 8 per scene, of which ≤ 2 cast shadows. ≤ 16384 instances per mesh. ≤ 1,000,000 vertices per custom geometry.
- Zero idle CPU and memory-flat soak tests are unchanged.
- The fullscreen `<shader>` WGSL contract (`FULLSCREEN_WGSL_HEADER`, `u.resolution_time`, `u.params0/1`, `fft_band`) does not change.
- Commit steps run on a feature branch `feat/3d-engine-v0.2.0`. Execution begins by asking the user how to handle the currently uncommitted v0.1.x working tree (commit it first, or branch with it).

## Review Focus

1. **Hostile asset strings.** `map: "C:\\Windows\\win.ini"`, `"asset://../../x"`, `"\\\\server\\share\\a.png"`, `"http://x/a.png"`: each is rejected with a diagnostic, never opened, and the rest of the scene still renders. The test lives in Task 3.
2. **Degenerate numbers.** Canvas size 0, `segments: 0` or `100000`, `scale: 0`, NaN or Infinity in position/rotation, `radius: -1`: no panic. The value is clamped or the mesh is skipped, with a diagnostic. Tests are in Task 2 (sizes, segments), Task 6 (non-finite transforms) and Task 12 (canvas size 0).
3. **Corrupt files.** A truncated PNG, `.hdr`, or `.glb`, or a `.glb` that references a missing `.bin`: diagnostic, that mesh/env is skipped, and the frame still renders. Tests are in Tasks 5, 9, and 11.
4. **Cache growth.** Many widgets share one renderer. The texture cache is capped at 256MB of GPU bytes (LRU), the env cache at 4 entries, and the pipeline cache at `MAX_CACHED_SHADERS` (16) plus 32 surface-hook pipelines (LRU). The soak test is in Task 13.
5. **GPU unavailable or device lost.** The 3D node emits a `gpu_unavailable` error diagnostic and draws nothing, and the rest of the 2D widget still renders. The test is in Task 12 (inject via a test-only constructor `Wgpu3dRenderer::unavailable_for_test()`).

---

## File Structure

```
crates/lightitup-protocol/src/scene.rs            # Scene3dSpec & friends extended; Diagnostic
crates/lightitup-render/src/wgpu_3d/mod.rs        # Wgpu3dRenderer: device, caches, render_scene orchestration (from wgpu_3d.rs)
crates/lightitup-render/src/wgpu_3d/geometry.rs   # Vertex3d, unit primitives, custom geometry, tangents, wireframe
crates/lightitup-render/src/wgpu_3d/camera.rs     # view/proj (persp+ortho), fit, transform composition (groups/instances)
crates/lightitup-render/src/wgpu_3d/hooks.rs      # WGSL assembly, naga validation, line remapping
crates/lightitup-render/src/wgpu_3d/textures.rs   # WIC decode, .hdr decode, GPU texture LRU cache
crates/lightitup-render/src/wgpu_3d/shadows.rs    # shadow map passes + light-space fitting
crates/lightitup-render/src/wgpu_3d/ibl.rs        # env cubemap from equirect / sky hook, prefilter, BRDF LUT
crates/lightitup-render/src/wgpu_3d/post.rs       # bloom chain + tonemap/sRGB/premultiply pass
crates/lightitup-render/src/wgpu_3d/gltf_load.rs  # static glTF 2.0 → meshes + materials
crates/lightitup-render/src/wgpu_3d/diagnose.rs   # frame/scene diagnostics (black, blown, frustum, NaN, no light)
crates/lightitup-render/src/wgpu_3d/shaders/pbr.wgsl      # mesh VS/FS: PBR, lights, shadows, IBL, fog, surface hook call
crates/lightitup-render/src/wgpu_3d/shaders/lib.wgsl      # math utility library prepended to every hook
crates/lightitup-render/src/wgpu_3d/shaders/post.wgsl     # bloom down/up + tonemap operators
crates/lightitup-render/src/wgpu_3d/shaders/ibl.wgsl      # equirect→cube, prefilter, irradiance, BRDF LUT
crates/lightitup-render/src/assets.rs             # resolve_widget_assets (shared by daemon, MCP preview, CLI)
crates/lightitup-render/src/d2d_headless.rs       # Canvas3d branch uses render_scene; collects diagnostics
crates/lightitup-runtime/src/prelude.js           # canvas3d recorder: new API, prop validation, placement helpers
crates/lightitup-agent/src/sdk_widget.d.ts, sdk_guide.md, mcp.rs, preview.rs
crates/lightitup-cli/src/main.rs                  # PreviewReport.diagnostics/stats3d, asset resolution
crates/lightitup-daemon/src/engine.rs, showcase.rs
examples/orbital-3d, shader-aurora, lunar-observatory  # retuned
```

---

### Task 1: Protocol types for the v0.2.0 scene

**Files:**
- Modify: `crates/lightitup-protocol/src/scene.rs:385-530` (Scene3dSpec, Camera3dSpec, Light3dSpec, Mesh3dSpec, defaults)
- Modify: `crates/lightitup-protocol/src/lib.rs` (re-exports)
- Test: `crates/lightitup-protocol/src/scene.rs` `mod tests`

**Interfaces:**
- Produces (all `#[serde(default, rename_all = "camelCase")]`, `Debug, Clone, Serialize, Deserialize, PartialEq`):
  - `Diagnostic { severity: Severity, code: String, message: String, hint: Option<String>, source: Option<String> }`, with `enum Severity { Error, Warning }` serialized as `"error"` / `"warning"`.
  - `Scene3dSpec` adds: `environment: Option<Environment3dSpec>`, `tone_mapping: ToneMapping`, `exposure: f32` (1.0), `bloom: Option<Bloom3dSpec>`, `fog: Option<Fog3dSpec>`, `diagnostics: Vec<Diagnostic>`, `width: Option<f32>`, `height: Option<f32>`. `ambient_intensity` defaults to **0.0**.
  - `enum ToneMapping { None, #[default] Neutral, Aces, Agx, Reinhard }`, serialized lowercase.
  - `Environment3dSpec { map: Option<String>, wgsl: Option<String>, intensity: f32 (1.0), background: bool, rotation_deg: f32 }`
  - `Bloom3dSpec { threshold: f32 (1.0), strength: f32 (0.5), radius: f32 (0.5) }`
  - `Fog3dSpec { color: String ("#ffffff"), density: Option<f32>, near: Option<f32>, far: Option<f32> }`
  - `Camera3dSpec` adds `#[serde(alias = "fov")]` on `fov_deg`, `kind: CameraKind` (`#[serde(rename = "type")]`, `Perspective` default | `Orthographic`), `ortho_height: f32` (2.0, visible world height), `fit: Option<CameraFit { targets: Vec<String> /* mesh keys; empty = all */, padding: f32 (0.1) }>`
  - `Light3dSpec`: `kind` becomes `LightKind { Directional (default), Point, Spot, Hemisphere, Ambient }` serialized lowercase. It adds `target: [f32;3]` ([0,0,0]), `distance: f32` (0 = infinite), `decay: f32` (2.0), `angle_deg: f32` (60.0), `penumbra: f32` (0.0), `ground_color: Option<String>`, `cast_shadow: bool`, `shadow_bias: f32` (-0.0005), `shadow_normal_bias: f32` (0.02), `shadow_radius: f32` (1.0), `shadow_map_size: u32` (2048).
  - `Mesh3dSpec` adds:
    - `key: Option<String>`
    - `#[serde(alias = "metallic")] metalness: f32` (0.0); `roughness` defaults to 1.0; `color` defaults to `"#ffffff"`
    - `emissive_intensity: f32` (1.0), `transparent: bool`, `side: Side { Front (default), Back, Double }`
    - `map`, `normal_map`, `roughness_map`, `metalness_map`, `emissive_map`, `ao_map`: `Option<String>`; `normal_scale: f32` (1.0)
    - `wgsl: Option<String>`, `uniforms: Vec<f32>`
    - `radius`, `height`, `width`, `depth`, `tube`, `inner_radius`: `Option<f32>`
    - `geometry: Option<Geometry3dSpec { positions: Vec<f32>, normals: Vec<f32>, uvs: Vec<f32>, indices: Vec<u32> }>`
    - `model: Option<String>`
    - `instances: Vec<Instance3dSpec { position: [f32;3], rotation_deg: [f32;3], scale: [f32;3] ([1,1,1]), color: Option<String> }>`
    - `parents: Vec<Transform3dSpec { position, rotation_deg, scale }>` (outermost first)
    - `cast_shadow: bool`, `receive_shadow: bool`
  - Rotation in radians is converted to degrees in JS (Task 7), so the protocol carries degrees only.

- [ ] **Step 1: Write failing tests**

```rust
#[test]
fn parses_v010_scene_json_with_aliases() {
    let raw = r#"{"camera":{"position":[0,0,5],"fov":30},"lights":[{"position":[1,2,3],"kind":"point"}],
                  "meshes":[{"primitive":"sphere","metallic":0.7}]}"#;
    let s: Scene3dSpec = serde_json::from_str(raw).unwrap();
    assert_eq!(s.camera.fov_deg, 30.0);
    assert_eq!(s.lights[0].kind, LightKind::Point);
    assert_eq!(s.meshes[0].metalness, 0.7);
    assert_eq!(s.ambient_intensity, 0.0);
    assert_eq!(s.tone_mapping, ToneMapping::Neutral);
}
#[test]
fn mesh_defaults_match_three_standard_material() {
    let m = Mesh3dSpec::default();
    assert_eq!((m.color.as_str(), m.roughness, m.metalness), ("#ffffff", 1.0, 0.0));
    assert!(!m.cast_shadow && !m.receive_shadow);
}
#[test]
fn diagnostic_severity_serializes_lowercase() {
    let d = Diagnostic { severity: Severity::Error, code: "x".into(), message: "m".into(), hint: None, source: None };
    assert!(serde_json::to_string(&d).unwrap().contains(r#""severity":"error""#));
}
```

- [ ] **Step 2: Run** `cargo test -p lightitup-protocol`. Expected: FAIL (types missing).
- [ ] **Step 3: Implement the types above.** Update `roundtrips_canvas3d_scene_spec_json` to the new fields.
- [ ] **Step 4: Run** `cargo test -p lightitup-protocol`. Expected: PASS. Then run `cargo check --workspace` and fix compile fallout in `wgpu_3d.rs` (`metallic`→`metalness`, `kind: String`→`LightKind`) without behavior changes yet.
- [ ] **Step 5: Commit** `feat(protocol): v0.2.0 scene3d types, diagnostics, three.js-compatible defaults`

---

### Task 2: Module split + correct unit-sized geometry

**Files:**
- Move: `crates/lightitup-render/src/wgpu_3d.rs` → `crates/lightitup-render/src/wgpu_3d/mod.rs` (`git mv`)
- Create: `crates/lightitup-render/src/wgpu_3d/geometry.rs` (move `build_*`, `push_quad`, `vtx`, `triangles_to_wireframe_lines`, `build_primitive_geometry` here)
- Test: `geometry.rs` `mod tests`

**Interfaces:**
- Produces:
  - `#[repr(C)] Vertex3d { position: [f32;3], normal: [f32;3], uv: [f32;2], tangent: [f32;4] }` (vertex color removed; per-instance color moves to the instance buffer in Task 6).
  - `pub(crate) struct Geometry { vertices: Vec<Vertex3d>, indices: Vec<u32> }`
  - `pub(crate) fn build_primitive(mesh: &Mesh3dSpec, diags: &mut Vec<Diagnostic>) -> Option<Geometry>` (returns `None` + `unknown_primitive` error for unknown names; the message lists `SUPPORTED_3D_PRIMITIVES`).
  - `pub(crate) fn build_custom(g: &Geometry3dSpec, diags: &mut Vec<Diagnostic>) -> Option<Geometry>` (computes normals if `normals` is empty; `invalid_geometry` error if lengths aren't multiples of 3/2 or an index is out of range; cap of 1,000,000 vertices).
  - `pub(crate) fn compute_tangents(g: &mut Geometry)` (per-triangle UV-derivative tangents, accumulated and Gram–Schmidt orthonormalized, `w` = handedness).
  - `pub(crate) fn wireframe_indices(g: &Geometry, primitive: &str) -> Vec<u32>`
- Unit sizes (default params, all centered at the origin and fitting in a 1×1×1 box):

  | primitive | defaults |
  |---|---|
  | `box`/`cube` | width = height = depth = 1 |
  | `sphere` | radius 0.5, `segments` 48 (clamp 8..=256) |
  | `icosphere` | radius 0.5, `segments` = subdiv 3 (clamp 0..=5) |
  | `torus` | radius 0.35, tube 0.15 (outer extent 0.5), segments 64 (clamp 12..=256) |
  | `cylinder` | radius 0.5, height 1 |
  | `cone` | radius 0.5, height 1 |
  | `octahedron` | radius 0.5 |
  | `plane` | 1×1 in XY facing +Z |
  | `ring` | inner 0.25, outer 0.5 in XY facing +Z |

  Explicit `radius` / `tube` / `height` / `width` / `depth` / `inner_radius` override the defaults. Negative or zero size → clamped to 1e-4 with an `invalid_value` warning.

- [ ] **Step 1: Write failing tests**

```rust
#[test]
fn every_primitive_winds_outward_ccw() {
    for p in SUPPORTED_3D_PRIMITIVES {
        let g = build_primitive(&Mesh3dSpec { primitive: p.to_string(), ..Default::default() }, &mut vec![]).unwrap();
        for t in g.indices.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| g.vertices[i as usize].position);
            let n = cross3(sub3(b, a), sub3(c, a));
            let centroid = [(a[0]+b[0]+c[0])/3.0, (a[1]+b[1]+c[1])/3.0, (a[2]+b[2]+c[2])/3.0];
            // planar primitives face +Z; closed ones face away from origin
            let outward = if matches!(*p, "plane" | "ring") { [0.0, 0.0, 1.0] } else { centroid };
            if dot3(n, n) > 1e-12 { assert!(dot3(n, outward) > 0.0, "{p} has an inward triangle"); }
        }
    }
}
#[test]
fn every_primitive_fits_unit_box_and_has_uv_tangent() { /* max |coord| <= 0.5+1e-4; uv in [0,1]; |tangent.xyz|≈1, tangent·normal≈0 */ }
#[test]
fn unknown_primitive_is_an_error_diagnostic() {
    let mut d = vec![];
    assert!(build_primitive(&Mesh3dSpec { primitive: "sphear".into(), ..Default::default() }, &mut d).is_none());
    assert_eq!(d[0].code, "unknown_primitive"); assert!(d[0].message.contains("sphere"));
}
#[test]
fn custom_geometry_computes_normals_and_rejects_bad_indices() { /* 1 triangle without normals -> normal (0,0,1); index 9 on 3 verts -> None + invalid_geometry */ }
#[test]
fn degenerate_params_clamp_with_warning() { /* segments 0 and 100000 clamp; radius -1 -> invalid_value warning, Some(geometry) */ }
```

- [ ] **Step 2: Run** `cargo test -p lightitup-render wgpu_3d::geometry`. Expected: FAIL.
- [ ] **Step 3: Implement.** Rewrite `build_uv_sphere`, `build_cylinder` and `build_cone` with CCW-outward winding. Everything else is per the Interfaces.
- [ ] **Step 4: Run** `cargo test -p lightitup-render`. Expected: PASS. The existing `renders_3d_meshes_and_rejects_invalid_wgsl` may need its torus scale updated; keep its assertions.
- [ ] **Step 5: Commit** `fix(3d): outward winding, unit-sized primitives with UVs/tangents, custom geometry`

---

### Task 3: Shared asset resolution + diagnostics plumbing to every preview

**Files:**
- Create: `crates/lightitup-render/src/assets.rs`
- Modify: `crates/lightitup-render/src/lib.rs` (export `resolve_widget_assets`)
- Modify: `crates/lightitup-daemon/src/engine.rs:2132` (delete `resolve_tree_assets`, call the shared fn)
- Modify: `crates/lightitup-agent/src/preview.rs:530` (delete `resolve_preview_assets`, call the shared fn; add `diagnostics` to the preview result JSON)
- Modify: `crates/lightitup-cli/src/main.rs:650-665,1188-1260` (call the shared fn before `compute_layout`; add `diagnostics: Vec<Diagnostic>` and `stats3d: Option<Render3dStats>` to `PreviewReport`)
- Modify: `crates/lightitup-daemon/src/showcase.rs:600-612` (add `"diagnostics"`)
- Modify: `crates/lightitup-render/src/d2d_headless.rs` (field `diagnostics: Mutex<Vec<Diagnostic>>`, `stats3d: Mutex<Render3dStats>`; `pub fn take_diagnostics(&self) -> Vec<Diagnostic>`; `pub fn take_stats3d(&self) -> Option<Render3dStats>`)
- Test: `assets.rs` `mod tests`; `crates/lightitup-agent` MCP preview test

**Interfaces:**
- Produces:
  - `pub fn resolve_widget_assets(node: &mut WidgetNode, base_dir: &Path) -> Vec<Diagnostic>`. It resolves `node.image` (existing `<img>` semantics unchanged). For every `scene3d` it resolves the mesh texture fields, `model`, and `environment.map`: `asset://` goes through `resolve_asset_uri`, then must exist under `<base>/assets` (canonicalized prefix check); `data:` passes through; anything else is set to `None` and pushes an `asset_path_rejected` error with `source: "mesh:<key|index>.<field>"`. A missing file is set to `None` and pushes `asset_not_found`. It also moves `scene3d.diagnostics` (from JS) into the returned list.
  - `#[derive(Serialize, Default, Clone, Debug)] #[serde(rename_all="camelCase")] pub struct Render3dStats { pub triangles: u64, pub draw_calls: u32, pub render3d_ms: f64 }` (in `lightitup-protocol::scene` so the CLI and agent share it).
- Report JSON gains `"diagnostics": [...]` and `"stats3d": {...}` in the CLI `--json` output, the MCP `preview_widget` result, and the showcase draft endpoint. The existing `warnings` field is unchanged.

- [ ] **Step 1: Write failing tests**

```rust
#[test]
fn rejects_hostile_3d_asset_strings_without_reading() {
    for bad in [r"C:\Windows\win.ini", "asset://../../x.png", r"\\server\share\a.png", "http://x/a.png", "file:///c:/a.png"] {
        let mut node = canvas3d_node_with_map(bad);
        let d = resolve_widget_assets(&mut node, tmp_bundle().path());
        assert_eq!(node.scene3d.as_ref().unwrap().meshes[0].map, None, "{bad}");
        assert_eq!(d[0].code, "asset_path_rejected");
    }
}
#[test]
fn resolves_bundle_asset_and_reports_missing() { /* asset://tex.png that exists -> absolute path under assets/; asset://nope.png -> None + asset_not_found */ }
#[test]
fn forwards_js_recorder_diagnostics() { /* scene3d.diagnostics = [unknown_prop] -> returned, scene3d.diagnostics emptied */ }
```

- [ ] **Step 2: Run** `cargo test -p lightitup-render assets`. Expected: FAIL.
- [ ] **Step 3: Implement** per the Interfaces and replace the three call sites (the CLI previously did not resolve `asset://` at all, which is a bug fixed here).
- [ ] **Step 4: Run** `cargo test --workspace`. Expected: PASS. Then run `cargo run -p lightitup-cli -- widget preview examples/orbital-3d --out target/o.png --json` and confirm the output contains the `"diagnostics"` and `"stats3d"` keys.
- [ ] **Step 5: Commit** `feat(3d): confined 3D asset resolution and diagnostics in all preview reports`

---

### Task 4: Linear HDR PBR pipeline, physical lights, tone mapping

**Files:**
- Create: `wgpu_3d/shaders/pbr.wgsl`, `wgpu_3d/shaders/post.wgsl` (tonemap part), `wgpu_3d/post.rs`, `wgpu_3d/camera.rs` (move `compute_view_proj`, `mat4_*`, `mat3_*`)
- Modify: `wgpu_3d/mod.rs` (remove `MESH_WGSL` and the hidden default lights in `pack_scene_uniforms`; new `render_scene`)
- Modify: `d2d_headless.rs:915-935` (call `render_scene`, push diagnostics and stats)
- Test: `wgpu_3d/mod.rs` tests

**Interfaces:**
- Produces:
  - `pub struct Rendered3d { pub bgra: Vec<u8>, pub diagnostics: Vec<Diagnostic>, pub stats: Render3dStats }`
  - `impl Wgpu3dRenderer { pub fn render_scene(&mut self, scene: &Scene3dSpec, width: u32, height: u32) -> Result<Rendered3d, RenderError> }`. `render_scene_bgra` is deleted; the only caller is `d2d_headless.rs`.
  - `camera.rs`: `#[derive(Clone, Copy, Debug)] pub(crate) struct Aabb { pub min: [f32;3], pub max: [f32;3] }` with `fn transform(&self, m: &[[f32;4];4]) -> Aabb` and `fn union(self, o: Aabb) -> Aabb`. It is used by Tasks 8, 11 and 12.
  - `pub(crate) fn parse_color_linear(s: &str, source: &str, diags: &mut Vec<Diagnostic>) -> [f32; 3]` (sRGB hex/rgba → linear; invalid → white plus an `invalid_color` error).
  - The scene uniform holds up to 8 lights: `struct GpuLight { pos_kind: vec4f, dir_range: vec4f, color_intensity: vec4f, spot_decay: vec4f /* cos_outer, cos_inner, decay, shadow_index(-1 none) */, ground: vec4f }`. A 9th or later light is dropped with a `too_many_lights` warning.
- Shading formulas (must match three.js r160 `MeshStandardMaterial` / `lights_physical_pars_fragment`):
  - Direct: `radiance = color*intensity*attenuation*NdotL`. Diffuse is `BRDF_Lambert = diffuseColor/π` with `diffuseColor = albedo*(1-metalness)`. Specular is GGX D · Smith-correlated V · Schlick F with `F0 = mix(0.04, albedo, metalness)`, `alpha = roughness²`, and roughness clamped to ≥ 0.0525 (three.js minimum). **There is no specular floor.**
  - Point/spot attenuation is three.js `getDistanceAttenuation`: `1/max(d^decay, 0.01)` × `saturate(1-(d/distance)^4)^2` when `distance > 0`.
  - Spot cone: `smoothstep(cos(angle), cos(angle*(1-penumbra)), dot(L, -spotDir))`.
  - Ambient: `irradiance = color*intensity`, then `diffuse += irradiance*BRDF_Lambert`. Hemisphere: `mix(groundColor, skyColor, 0.5*dot(N, up)+0.5)*intensity`, same BRDF.
  - Directional/spot direction is `normalize(target - position)` (three.js), the light travelling toward the target.
- Pass chain: the mesh pass renders to `Rgba16Float` MSAA 4× plus `Depth32Float`, then resolves. The post pass (fullscreen) does `color *= exposure` → tonemap → linear→sRGB encode → `rgb *= alpha` (premultiply) → `Bgra8Unorm`. Tonemap operators are ported from three.js `tonemapping_pars_fragment` (Neutral = Khronos PBR Neutral, ACESFilmic, AgX, Reinhard, plus None as clamp), each with a source-attribution comment (MIT).
- The fullscreen `<shader>` output is treated as sRGB display color: it is decoded to linear and written to the HDR target as the background before meshes. Its WGSL contract is unchanged.
- `clearColor: null` gives a transparent background (alpha 0).

- [ ] **Step 1: Write failing tests** (GPU tests; skip with `eprintln!` + return when `probe_3d_gpu().available` is false, as the existing test does)

```rust
#[test]
fn matte_sphere_has_no_specular_hotspot() {
    // camera [0,0,3] looking at origin; directional light from camera direction, intensity 3; roughness 1, metalness 0, color #808080
    // Lambert-only expected center radiance = lin(0.5)*3/π ≈ 0.204 -> neutral tonemap ≈ identity -> sRGB ≈ 0.49 -> byte ≈ 125
    let px = center_pixel(&r.bgra, 128);
    assert!((px[2] as i32 - 125).abs() <= 6, "got {:?}", px);
    // brightest pixel is not brighter than center by >3 (no hotspot)
}
#[test]
fn no_lights_renders_black_not_hidden_fill() { /* lit mesh, lights=[], ambient 0 -> all opaque pixels rgb <= 2 */ }
#[test]
fn point_light_follows_inverse_square() { /* plane at distance 1 vs 2 from point light: ratio of linear radiance ≈ 4 (±10%), tone_mapping None, exposure 0.1 to stay below 1 */ }
#[test]
fn transparent_background_is_premultiplied() { /* every pixel satisfies r,g,b <= a */ }
#[test]
fn tone_mapping_modes_all_compile_and_differ_for_hdr_input() { /* emissive 8.0 white: None clamps to 255; Neutral/Aces/Agx/Reinhard produce distinct center values */ }
#[test]
fn invalid_color_is_diagnosed() { /* color "#zzz" -> invalid_color error, renders white */ }
```

- [ ] **Step 2: Run** `cargo test -p lightitup-render wgpu_3d`. Expected: FAIL.
- [ ] **Step 3: Implement** per the Interfaces. Uniform layout and bind groups are the builder's call.
- [ ] **Step 4: Run** `cargo test -p lightitup-render`. Expected: PASS, including the existing D2D canvas3d tests.
- [ ] **Step 5: Commit** `feat(3d): linear HDR PBR (three.js-compatible lights), tone mapping, no hidden lights`

---

### Task 5: Textures (PNG/JPG via WIC) on the standard material

**Files:**
- Create: `wgpu_3d/textures.rs`
- Modify: `wgpu_3d/shaders/pbr.wgsl`, `wgpu_3d/mod.rs`
- Test: `textures.rs` tests (fixtures generated in-test with the `png` crate, already a dependency)

**Interfaces:**
- Produces:
  - `pub(crate) struct GpuTexture { pub view: wgpu::TextureView, pub gpu_bytes: u64 }` and `pub(crate) struct TextureCache` (LRU by GPU bytes, cap 256 MiB). Key: (absolute path or data-URI hash, mtime, file len, `srgb: bool`).
  - `pub(crate) fn decode_ldr(path_or_data_uri: &str) -> Result<(u32, u32, Vec<u8> /*RGBA8*/), String>` (WIC, `GUID_WICPixelFormat32bppRGBA`).
  - `impl TextureCache { pub fn get(&mut self, device, queue, uri: &str, srgb: bool, diags: &mut Vec<Diagnostic>, source: &str) -> Option<Arc<GpuTexture>> }`. Mip chain generated on upload (render-pass blit). A texture > 4096 in either dimension → `texture_too_large` error; a decode failure → `asset_decode_failed` error. Both return `None`, and the material treats that slot as unset.
- Semantics (three.js): `map` and `emissiveMap` are sRGB. `normalMap`, `roughnessMap` (G channel), `metalnessMap` (B channel) and `aoMap` (R channel) are linear. Factors multiply maps. `normalScale` scales tangent-space XY. The sampler is linear, mipmapped, repeat, anisotropy 8.

- [ ] **Step 1: Write failing tests:** `checker_map_shows_two_colors` (2×2 black/white PNG mapped on a plane gives both dark and bright regions); `normal_map_changes_shading` (a flat normal map (128,128,255) renders the same as no map ±2; a tilted one (255,128,128) differs); `corrupt_png_diagnoses_and_still_renders` (truncated bytes → `asset_decode_failed`, mesh rendered in base color); `oversized_texture_rejected` (4097×1 → `texture_too_large`).
- [ ] **Step 2: Run** `cargo test -p lightitup-render wgpu_3d::textures`. Expected: FAIL.
- [ ] **Step 3: Implement** per the Interfaces.
- [ ] **Step 4: Run** `cargo test -p lightitup-render`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(3d): PBR texture maps with sRGB/linear semantics and LRU GPU cache`

---

### Task 6: WGSL surface hooks, utility library, validation with line mapping; groups and instancing

**Files:**
- Create: `wgpu_3d/hooks.rs`, `wgpu_3d/shaders/lib.wgsl`
- Modify: `wgpu_3d/shaders/pbr.wgsl` (calls `surface(s)`), `wgpu_3d/camera.rs` (parents/instances), `wgpu_3d/mod.rs`, `crates/lightitup-render/Cargo.toml` (+ `naga = { version = "30.0.2", features = ["wgsl-in"] }`, the same version as in `Cargo.lock`)
- Test: `hooks.rs` tests, `mod.rs` tests

**Interfaces:**
- WGSL contract, prepended by the engine (exact field names; these go verbatim into the SDK docs in Task 13):

```wgsl
struct SurfaceIn { world_pos: vec3f, normal: vec3f, tangent: vec4f, uv: vec2f, view_dir: vec3f, time: f32, params: array<vec4f, 4> }
struct Surface   { albedo: vec3f, alpha: f32, normal: vec3f, roughness: f32, metalness: f32, emissive: vec3f, ao: f32 }
fn default_surface(s: SurfaceIn) -> Surface;   // standard material (factors+maps) at this pixel, linear colors, world-space normal
// agent provides: fn surface(s: SurfaceIn) -> Surface
```

- `lib.wgsl` functions (math only): `hash11/hash21/hash22/hash31/hash33`, `value_noise2/3`, `gradient_noise2/3`, `simplex2/3`, `fbm2(p, octaves: i32)`, `fbm3`, `voronoi2(p) -> vec2f /*F1,F2*/`, `voronoi3`, `srgb_to_linear(c)`, `linear_to_srgb(c)`, `remap(v, a, b, c, d)`, `rotate2(p, angle)`, `perturb_normal(n: vec3f, world_pos: vec3f, height: f32, strength: f32) -> vec3f` (screen-space-derivative bump via `dpdx/dpdy`), `tbn_normal(n, tangent, ts_normal) -> vec3f`.
- `params` = up to 16 floats from `mesh.uniforms`, zero-padded. More than 16 → `too_many_uniforms` warning, truncated. `time` = seconds since UNIX epoch mod 86400, as f32 (precision-safe within a day).
- Produces:
  - `pub(crate) fn assemble_surface_wgsl(agent: &str) -> (String, u32 /*prefix_lines*/)`
  - `pub(crate) fn validate_wgsl(src: &str, prefix_lines: u32, source: &str) -> Result<(), Diagnostic>` (naga `front::wgsl::parse_str` + `valid::Validator`; the error location line minus `prefix_lines` is reported as `line L:C` inside the agent's hook. `code: "wgsl_compile_error"`. The hint quotes the offending agent line. An error in the prefix itself is reported as `missing or mistyped fn surface(s: SurfaceIn) -> Surface`.)
  - Pipeline cache key = hash(assembled source, vertex layout, side, transparent). LRU of 32 surface pipelines.
  - A failing hook renders that mesh with a solid magenta emissive debug material (`#ff00ff`), and every other mesh renders normally.
- Groups: world = parents[0] × … × parents[n-1] × mesh TRS. Instances: per-instance `mat4` + linear color in a vertex buffer (step mode Instance); final = world × instance. `instances.len() > 16384` → truncated with a `too_many_instances` warning. Non-finite values in any transform → that mesh/instance is skipped with a `non_finite_value` error.

- [ ] **Step 1: Write failing tests:**
  - `surface_hook_sets_albedo_per_pixel`: the hook returns red where `uv.x < 0.5`, green otherwise; the plane shows both hues.
  - `hook_compile_error_reports_agent_line`: agent source `"fn surface(s: SurfaceIn) -> Surface {\n  var o = default_surface(s);\n  o.albedo = vec3f(1.0, 0.0);\n  return o;\n}"` gives `wgsl_compile_error` with the message containing `line 3`; the mesh renders magenta and a second plain mesh renders normally.
  - `lib_noise_functions_compile`: a hook calling every lib fn once validates.
  - `group_transform_composes`: a parent at position [1,0,0] plus a child at [1,0,0] projects to the same pixel as a lone mesh at [2,0,0].
  - `instances_draw_n_copies`: 3 instances at distinct x give 3 separate blobs (connected-component count on the alpha mask).
  - `nan_transform_skips_mesh_with_error`.
- [ ] **Step 2: Run** `cargo test -p lightitup-render wgpu_3d::hooks wgpu_3d::tests`. Expected: FAIL.
- [ ] **Step 3: Implement** per the Interfaces.
- [ ] **Step 4: Run** `cargo test -p lightitup-render`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(3d): WGSL surface hooks with mapped errors, math lib, groups, GPU instancing`

---

### Task 7: JS recorder: familiar API, prop validation, placement helpers

**Files:**
- Modify: `crates/lightitup-runtime/src/prelude.js:150-240` (`__createCanvas3dRecorder`), `:340-357` (child scene items)
- Test: `crates/lightitup-runtime/src/js_runtime.rs` tests

**Interfaces:**
- Consumes: the Task 1 JSON field names (camelCase).
- `ctx` methods (all return `undefined` unless stated):
  - `clear(color|null)`, `ambient(color, intensity)`
  - `camera(position, target?, opts?)`; opts include `fov`, `type: "orthographic"`, `orthoHeight`, `fit: {targets?, padding?}`
  - `light(kindOrPosition, opts?)`: a string first arg is the kind and `opts.position` is used; an array first arg keeps v0.1.0 behavior (`opts.kind`).
  - `mesh(primitive, opts)` plus the shorthands `cube/box/sphere/icosphere/torus/cylinder/cone/octahedron/plane/ring(opts)`
  - `geometry({positions, normals?, uvs?, indices?}, opts)` (primitive `"custom"`)
  - `model(uri, opts)` (primitive `"model"`)
  - `instances(primitiveOrGeometry, transforms: Array<{position?, rotation?, rotationDeg?, scale?, color?}>, opts)`
  - `group(transform, fn)` pushes onto a parents stack while running `fn()` and pops it after
  - `environment({map?|wgsl?, intensity?, background?, rotationDeg?})`, `fog({...})`, `bloom({...})`, `toneMapping(mode)`, `exposure(v)`, `shader(wgsl, opts)` (unchanged)
  - `pixelToWorld(x, y, depth = 0) -> [x, y, z]`, `worldPerPixel(depth = 0) -> number`
- Option semantics:
  - `opts.material` is flattened onto mesh opts (`{...opts, ...opts.material}`; `material.wgsl` becomes the mesh `wgsl`).
  - `rotation` (radians) is converted to `rotationDeg`. Number `scale` becomes `[s,s,s]`.
  - `opacity < 1` sets `transparent: true`.
  - Defaults are three.js: white, roughness 1, metalness 0.
- `<canvas3d>` props `width`/`height` (numbers) go to `scene.width/height`, as do `environment`, `toneMapping`, `exposure`, `bloom` and `fog` props.
- Validation (appends to `scene.diagnostics`, never throws):
  - unknown option key → `unknown_prop` warning. The hint is `did you mean "<nearest>"?` when the Levenshtein distance is ≤ 2 against that call's allowed-key list, which is defined once per method.
  - Non-numeric or non-finite numbers → `invalid_value` warning; the value is dropped.
- Placement math (target-plane semantics, documented in Task 13):
  - The plane is perpendicular to the view direction through `camera.target`, moved `depth` units toward the camera.
  - Perspective: `halfH = dist*tan(fov/2)`, with `dist = |target - position| - depth`.
  - Orthographic: `halfH = orthoHeight/2`.
  - World point = `target' + right*((x/W)*2-1)*halfH*aspect + up*(1-(y/H)*2)*halfH`.
  - Calling a helper when the camera was never set explicitly → `camera_not_set` warning (uses the default camera). With `camera.fit` set → `pixel_to_world_with_fit` warning. When `scene.width/height` is unknown → `canvas_size_unknown` warning, returns `[0,0,0]` / `0`.
- Default camera when none is set: `position [0,0,5]`, `target [0,0,0]`, `fov 50` (three.js `PerspectiveCamera` default fov).

- [ ] **Step 1: Write failing tests** (TSX through `render` like `executes_3d_canvas_scene3d_and_wgsl_shader_tsx`):
  - `recorder_flattens_material_and_converts_radians`: `ctx.sphere({rotation:[Math.PI,0,0], material:{roughness:0.3, wgsl:"x"}})` gives `rotationDeg[0]≈180`, `roughness 0.3`, `wgsl "x"`.
  - `recorder_flags_unknown_prop_with_suggestion`: `ctx.box({metalnes:1})` gives the `unknown_prop` hint `did you mean "metalness"?`.
  - `pixel_to_world_maps_corners`: camera `[0,0,10]`→origin, fov 90, canvas 200×100: `pixelToWorld(0,0)` ≈ `[-20,10,0]`, `pixelToWorld(100,50)` ≈ `[0,0,0]`, and `worldPerPixel()` ≈ 0.2.
  - `group_and_instances_record_parents`: a nested `group` produces `parents.length == 2` on inner meshes and `0` after the group closes.
  - `light_accepts_kind_string_and_legacy_array`.
  - `opacity_sets_transparent`.
- [ ] **Step 2: Run** `cargo test -p lightitup-runtime js_runtime`. Expected: FAIL.
- [ ] **Step 3: Implement** per the Interfaces.
- [ ] **Step 4: Run** `cargo test -p lightitup-runtime`. Expected: PASS (including the soak test).
- [ ] **Step 5: Commit** `feat(3d): three.js-familiar canvas3d recorder with prop validation and pixel placement`

---

### Task 8: Shadows (directional + spot)

**Files:** Create `wgpu_3d/shadows.rs`. Modify `pbr.wgsl` and `mod.rs`. Tests go in `shadows.rs`.

**Interfaces:**
- `pub(crate) fn light_view_proj(light: &Light3dSpec, casters_receivers_aabb: Aabb) -> [[f32;4];4]`
  - Directional: orthographic along `target-position`, bounds fitted to the world AABB of all `castShadow || receiveShadow` meshes, expanded 5%.
  - Spot: perspective with fov `2*angle`, near 0.05, far = AABB-far distance.
- The shadow atlas holds 2 `Depth32Float` layers (`shadow_map_size` of the first caster, clamped 256..=4096). A third or later casting light → `too_many_shadow_casters` warning; that light is rendered unshadowed.
- Filtering: PCF on a 16-tap Poisson disk scaled by `shadow_radius` texels. `shadow_bias` is applied in light clip depth and `shadow_normal_bias` along the normal in world units × texel size. Only meshes with `castShadow` are drawn into the map; only meshes with `receiveShadow` sample it. `castShadow` on a point light → `unsupported_shadow` warning.

- [ ] **Step 1: Write failing tests:** `box_casts_shadow_on_ground` (light from above, box `castShadow`, plane `receiveShadow`: the plane pixels under the box are ≥ 40% darker than unshadowed plane pixels); `receive_shadow_false_ignores_shadow`; `third_shadow_caster_warns`; `no_shadow_acne_on_lit_plane` (a lit receiving plane with no casters: luminance std-dev across plane pixels < 2/255).
- [ ] **Step 2: Run** `cargo test -p lightitup-render wgpu_3d::shadows`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test -p lightitup-render`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(3d): PCF shadow maps for directional and spot lights`

---

### Task 9: Image-based lighting (equirect PNG/JPG/.hdr or WGSL sky) + background

**Files:** Create `wgpu_3d/ibl.rs` and `shaders/ibl.wgsl`; add the RGBE decoder to `textures.rs`. Modify `pbr.wgsl` and `mod.rs`. Tests go in `ibl.rs`.

**Interfaces:**
- `pub(crate) fn decode_hdr(bytes: &[u8]) -> Result<(u32, u32, Vec<[f32;3]>), String>` (Radiance RGBE: header `#?RADIANCE`/`#?RGBE`, `FORMAT=32-bit_rle_rgbe`, `-Y H +X W`, new-style RLE scanlines plus flat fallback).
- Sky hook contract (prepended `lib.wgsl`): `fn sky(dir: vec3f) -> vec3f` returns linear HDR radiance for a world direction (+Y up). It is validated through `hooks::validate_wgsl` with `source: "environment"`.
- `pub(crate) struct EnvCache` (cap 4, LRU). Key: hash(map uri + mtime | sky wgsl source) + `rotation_deg`. Per entry:
  - base cubemap 512² `Rgba16Float`
  - specular prefiltered cubemap 256² with 6 mips (GGX importance sampled, 64 samples/texel, roughness = mip/5)
  - irradiance cubemap 32² (cosine convolution)
- The BRDF LUT is 128² `Rg16Float`, generated once in `Wgpu3dRenderer::new`.
- Shading adds `envIntensity × (diffuse·irradiance(N) + prefiltered(R, roughness)·(F0·A + B))` with three.js `EnvironmentBRDF` semantics, multiplied by `ao`.
- `background: true` draws the base cubemap behind everything (no fog, rotated by `rotation_deg`, at `intensity`) and makes the frame opaque. Otherwise the `clearColor`/transparent background stays. `.hdr`, `.png` and `.jpg` are accepted; any other extension → `asset_decode_failed`.

- [ ] **Step 1: Write failing tests:** `decodes_rle_and_flat_hdr` (an in-test encoded 4×2 RGBE image in both encodings round-trips to the expected floats ±1%); `truncated_hdr_diagnoses`; `sky_hook_lights_unlit_scene` (no lights, sky `return vec3f(1.0);`, white roughness-1 sphere: center byte ≥ 180); `mirror_sphere_reflects_env` (roughness 0.05, metalness 1, sky red above / blue below: the top half of the sphere is red-dominant and the bottom half blue-dominant); `env_background_is_opaque`; `bad_sky_hook_reports_environment_source`.
- [ ] **Step 2: Run** `cargo test -p lightitup-render wgpu_3d::ibl`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test -p lightitup-render`, then `cargo test -p lightitup-render --release perf_ -- --ignored`. Expected: PASS. The first prefilter is ≤ 150ms.
- [ ] **Step 5: Commit** `feat(3d): image-based lighting from equirect images or WGSL sky, env background`

---

### Task 10: Bloom + fog

**Files:** Modify `wgpu_3d/post.rs`, `shaders/post.wgsl`, and `pbr.wgsl` (fog). Tests go in `post.rs`.

**Interfaces:**
- Bloom (only when `scene.bloom` is `Some`):
  - Bright pass `max(color - threshold, 0)` with soft knee 0.5·threshold on the HDR resolve.
  - 5-level 13-tap downsample / tent upsample chain (CoD:AW style); `radius` (0..1) lerps the upsample blend; the result is added × `strength` before exposure/tonemap.
  - Over transparent pixels: `alpha_out = clamp(alpha + max3(bloom_rgb), 0, 1)`, so glow is visible over the desktop.
- Fog: `density` set → exp² fog `1 - exp(-(density·d)²)`; else `near`/`far` → linear `smoothstep(near, far, d)` (three.js semantics); neither → `invalid_value` warning and no fog. Fog applies to meshes, not the env background.

- [ ] **Step 1: Write failing tests:** `bloom_spreads_light_beyond_emissive_edge` (an emissive 6.0 small sphere on transparent bg: pixels 6px outside the silhouette have alpha > 0 with bloom, = 0 without); `bloom_threshold_excludes_dim_pixels` (a 0.5-emissive mesh with threshold 1 gives an output identical to no bloom ±1); `linear_fog_fades_far_mesh_to_fog_color`; `exp2_fog_density_zero_is_noop`.
- [ ] **Step 2: Run** `cargo test -p lightitup-render wgpu_3d::post`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test -p lightitup-render`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(3d): bloom with alpha-aware glow and three.js-style fog`

---

### Task 11: Static glTF 2.0 models

**Files:** Create `wgpu_3d/gltf_load.rs`. Modify `Cargo.toml` (workspace dep `gltf = { version = "1", default-features = false, features = ["utils", "names", "KHR_materials_emissive_strength"] }`), `crates/lightitup-render/Cargo.toml`, and `mod.rs`. Tests go in `gltf_load.rs` (fixtures built in-test: a minimal `.glb` with one triangle + material, written by a small helper; plus a `.gltf` + external `.bin`).

**Interfaces:**
- `pub(crate) struct LoadedModel { pub parts: Vec<(Geometry, ModelMaterial /* same fields as the standard material: factors + Option<Arc<GpuTexture>> per map, side, alpha mode + cutoff */, [[f32;4];4] /*node world*/)>, pub aabb: Aabb }`
- `pub(crate) fn load_model(path_or_data_uri: &str, bundle_assets_dir: &Path, diags: &mut Vec<Diagnostic>, source: &str) -> Option<Arc<LoadedModel>>`. It is cached in an LRU (cap 16) keyed by path + mtime.
  - External buffers/images resolve relative to the model file and must stay under `bundle_assets_dir` (canonical prefix check). Otherwise → `asset_path_rejected`.
  - Images decode through `textures::decode_ldr` from bufferView bytes or a URI.
- Supported:
  - `POSITION`, `NORMAL`, `TEXCOORD_0`, `TANGENT` (computed via `compute_tangents` if absent), u8/u16/u32 indices
  - `pbrMetallicRoughness` factors and textures (G = roughness, B = metalness), `normalTexture` + scale, `occlusionTexture` (R), emissive factor/texture, `KHR_materials_emissive_strength`
  - `alphaMode` (`BLEND` → transparent, `MASK` → discard below `alphaCutoff`), `doubleSided` → `Side::Double`
  - node TRS/matrix hierarchy of the default scene
- Mesh-level props (`position/rotation/scale/parents/castShadow/receiveShadow`) wrap the whole model. Mesh `color`/`metalness`/`roughness` are **not** applied to glTF materials. Mesh `wgsl` hooks apply, with `default_surface` = the glTF material.
- Ignored, each producing a `gltf_feature_ignored` warning that names it: animations, skins, morph targets, cameras, `KHR_lights_punctual`. Unsupported required extensions (e.g. `KHR_draco_mesh_compression`, `EXT_meshopt_compression`) → `gltf_unsupported_extension` error and the model is skipped.
- Feeds `camera.fit` (Task 12) via `aabb`.

- [ ] **Step 1: Write failing tests:** `loads_glb_triangle_with_base_color`; `loads_gltf_with_external_bin`; `rejects_bin_escaping_bundle`; `truncated_glb_diagnoses_and_scene_renders`; `animation_present_warns_ignored`; `draco_required_is_error`.
- [ ] **Step 2: Run** `cargo test -p lightitup-render wgpu_3d::gltf_load`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test -p lightitup-render`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(3d): static glTF 2.0 models with PBR materials and confined external resources`

---

### Task 12: Camera (ortho + fit) and frame/scene diagnostics

**Files:** Create `wgpu_3d/diagnose.rs`. Modify `camera.rs`, `mod.rs` and `d2d_headless.rs` (the `gpu_unavailable` path). Tests go in `diagnose.rs`, `camera.rs` and `d2d_headless.rs`.

**Interfaces:**
- `camera.rs`: `pub(crate) fn resolve_camera(cam: &Camera3dSpec, scene_aabbs: &[(Option<&str>, Aabb)], aspect: f32, diags) -> ResolvedCamera { view, proj, position }`.
  - Orthographic uses `ortho_height`.
  - `fit` keeps the camera's direction (`target - position`) and moves the camera along it, plus re-targeting to the AABB center, until the bounding sphere of the selected meshes (keys; empty = all) fills the view with `padding` (fraction of view). Ortho fit sets the effective height.
  - Unknown fit key → `unknown_fit_target` warning.
- `diagnose.rs`: `pub(crate) fn frame_diagnostics(bgra: &[u8], w: u32, h: u32, scene: &Scene3dSpec, cam: &ResolvedCamera, aabbs: &[(String /*source*/, Aabb)]) -> Vec<Diagnostic>` with these exact rules:
  - `frame_black` (warning): among pixels with alpha ≥ 0.5, ≥ 99% have max(rgb) < 8/255, and at least one such pixel exists.
  - `frame_blown_out` (warning): among pixels with alpha ≥ 0.5, ≥ 40% have min(rgb) ≥ 250/255.
  - `mesh_outside_view` (warning, source = mesh): the AABB is fully outside the frustum.
  - `camera_inside_mesh` (warning): the camera position is inside a non-plane mesh's AABB shrunk by 10%.
  - `no_light` (warning): no lights, no environment, ambient intensity 0, and no mesh has emissive > 0 or a `wgsl` hook.
- `gpu_unavailable` (error): if `Wgpu3dRenderer::new` fails or the device is lost, the Canvas3d node draws nothing, pushes this diagnostic, and the 2D render continues. Add `#[cfg(test)] pub fn unavailable_for_test() -> D2dHeadlessRenderer`, a renderer whose 3D slot is permanently unavailable.
- `Render3dStats` is filled in: triangles drawn (including instances), draw calls, and `render3d_ms` (CPU wall time of `render_scene`).

- [ ] **Step 1: Write failing tests:**
  - `zero_size_canvas_renders_nothing_without_panic`: a 0×0 canvas3d node goes through `render_to_png` and returns Ok.
  - `fit_frames_mesh_far_away`: a sphere at [50,0,0] with `fit` → `mesh_outside_view` absent, and the sphere covers 30–90% of the frame height.
  - `ortho_height_controls_scale`.
  - `black_frame_rule`.
  - `blown_out_rule`.
  - `outside_view_names_mesh_key`.
  - `camera_inside_box_warns`.
  - `no_light_warns_but_emissive_silences`.
  - `canvas3d_without_gpu_still_renders_2d_text` (via `unavailable_for_test`).
- [ ] **Step 2: Run** `cargo test -p lightitup-render diagnose camera canvas3d_without_gpu`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test --workspace`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(3d): orthographic + fit camera and actionable frame diagnostics`

---

### Task 13: Agent docs, examples retune, soak, perf, size, version 0.2.0

**Files:**
- Modify: `crates/lightitup-agent/src/sdk_widget.d.ts:114-190` (every 3D type and prop, each with a JSDoc line giving units, range, default and meaning; the new `ctx` methods; the `SurfaceIn`/`Surface`/`sky` contracts as a doc comment)
- Modify: `crates/lightitup-agent/src/sdk_guide.md` (3D section):
  - coordinate system (+Y up, right-handed, camera looks at target, units are meters-ish and unit primitives fit in 1×1×1)
  - placement helpers with the target-plane definition
  - light units (three.js physical: directional intensity ~1–5 for daylight-ish; point/spot falloff inverse-square)
  - the full WGSL hook contract verbatim from Task 6, plus the `lib.wgsl` function list with signatures
  - asset rules (`asset://` under `assets/`; `.png/.jpg/.hdr/.glb/.gltf`)
  - every diagnostic code with a one-line fix
  - one minimal complete example (camera + one light + one mesh), and nothing stylistic
- Modify: `crates/lightitup-agent/src/mcp.rs:240,328,545` and `codemode.rs:275` (tool descriptions mention diagnostics and the hook contract; resources serve the updated text)
- Modify: `examples/orbital-3d`, `examples/shader-aurora`, `examples/lunar-observatory` (retune for unit primitives and physical lights; remove the `scale: [1,1,-1]` workaround; lunar: replace the `MARIA` spheres with a `surface` hook using `fbm3`/`voronoi3` and `perturb_normal`) and regenerate each `preview.png`
- Modify: `Cargo.toml` workspace `version = "0.2.0"`
- Test: `wgpu_3d/mod.rs` `soak_test_repeated_3d_renders_stay_flat` and `perf_static_frame_budget` (`#[ignore]`)

- [ ] **Step 1: Write the tests.**
  - `soak_test_repeated_3d_renders_stay_flat`: 300 renders cycling 8 distinct textures, 2 envs, a glTF and shadows; process working set after render 300 is ≤ render 50 + 24MB. Use the measurement helper the existing `soak_test_repeated_renders_reuse_memory_cleanly` uses.
  - `perf_static_frame_budget`: 440×240, 1 shadowed directional light, env from sky hook (warm cache), bloom, 20 meshes; median of 30 `render_scene` calls ≤ 8.0ms.
- [ ] **Step 2: Run** `cargo test -p lightitup-render soak_test_repeated_3d` and `cargo test -p lightitup-render --release perf_static_frame_budget -- --ignored`. Expected: PASS (fix the renderer if not).
- [ ] **Step 3: Update docs and examples** per Files. For each example, `cargo run --release -p lightitup-cli -- widget preview examples/<id> --out examples/<id>/preview.png --json` must report `diagnostics` with zero `error` entries and no `frame_black`/`frame_blown_out`. Read each PNG to confirm it by eye.
- [ ] **Step 4: Verify release:** `cargo test --workspace`; `cargo build --release -p lightitup-cli`; `(Get-Item target\release\lightitup.exe).Length -le 16148070` gives `True`; `.\target\release\lightitup.exe doctor --json` reports `gpu3d.available: true` and the new feature list (`pbr`, `ibl`, `shadows`, `bloom`, `gltf`, `surface-hooks`).
- [ ] **Step 5: Commit** `docs(3d): agent SDK + guide for v0.2.0 engine; retune 3D examples; bump to 0.2.0`

---

### Task 14: Blank-canvas agent eval (success criterion 3)

**Files:** Create `docs/superpowers/evals/2026-11-28-3d-v0.2.0-eval.md` (results). The agents write into `examples/eval-opus-3d/` and `examples/eval-ember-3d/`.

- [ ] **Step 1: Launch two `delegate_task` runs in parallel**, each with only this brief plus access to the built `lightitup.exe`: "Read `lightitup sdk` output (widget.d.ts + guide). Make a 3D desktop widget you're proud of in `examples/<dir>/`. Verify it with `lightitup widget preview … --json` until diagnostics have no errors; report the PNG path." Targets:
  - (a) Claude `claude-opus-5-5`
  - (b) OpenCode model `musaddiqr/kn/muse-ember-1-0:max` (full model name; no variant option)

  Call `orchestrator_capabilities` first.
- [ ] **Step 2: Record for each agent:** preview rounds needed, diagnostics per round, whether round 1 or 2 had zero errors and no black/blown frame, and the final PNG.
- [ ] **Step 3: Show both PNGs to the user** for the human judgment: is the Opus result clearly real 3D (lit, shaded, depth)?
- [ ] **Step 4: Triage every failure into engine/doc fixes.** No prompt tweaks. Add one task per fix to this plan, implement it, and re-run Step 1 once.
- [ ] **Step 5: Commit** `test(3d): blank-canvas agent eval results for v0.2.0`
