# Native 3D Engine (v0.2.0: static 3D) — Design

Status: draft for approval · 2026-11-28

## Intent

LightItUp is a blank-canvas widget engine authored by agents. Today its 3D layer
(`crates/lightitup-render/src/wgpu_3d.rs`) is too weak and too buggy for agents to
produce good work: Opus 5.5, given a blank canvas, made a Moon out of polka-dot
spheres. If Opus can't get there, a weaker model (DeepSeek) has no chance.

The fix is in the engine, not in prompts or presets. The engine must be a **capable,
correct, honest native 3D renderer**. The agent supplies every look: realistic, stylized,
or anything else. Agents succeed through the engine's power, its correctness, an API whose
names they already know, and feedback that tells them what went wrong.

## Scope by release

- **v0.2.0 (this design): static 3D.** A frame is rendered whenever the widget re-renders
  (data/state change, the existing tick). No frame loop.
- **v0.3.0 (later, separate design): motion.** A 60fps frame loop for 3D nodes,
  per-frame `draw(ctx, frame)`, zero-copy wgpu→composition texture sharing, filmstrip
  preview, and glTF animation/skinning/morph playback. v0.2.0 must not block it (see "Hooks for v0.3.0").

## Goals (v0.2.0)

1. **Correctness.** Fix what's broken today:
   - `sphere`, `cylinder`, `cone` have inverted winding under `FrontFace::Ccw` + `Face::Back`.
     Add a unit test that asserts every primitive's triangles face outward (normal · (centroid − mesh center) > 0).
   - `roughness: 1, metalness: 0` must be truly matte. The current shader always adds a 0.28 specular floor.
   - Unknown `primitive` silently becomes a cube. It must be an error naming the valid values.
   - With no lights, the engine injects two hidden lights, one of them blue (`#89b4fa`,
     `pack_scene_uniforms`). That is aesthetic lock-in and must go: no lights means no
     direct light. The preview reports the black frame as a warning instead.
   - Primitives have odd built-in sizes (torus 0.78/0.25, cylinder 0.65×1.4, cone 0.75×1.5).
     Every primitive becomes unit-sized (fits in a 1×1×1 box, centered at the origin), with
     explicit size params (`radius`, `height`, `tube`, `radialSegments`, …).
2. **Physically based shading.** Metalness/roughness PBR (GGX / Cook-Torrance, energy
   conserving), linear-space lighting, sRGB output, premultiplied alpha that stays correct
   over the transparent desktop.
3. **Material freedom.** The standard material parameters, plus a per-mesh **WGSL surface
   hook**. The agent computes albedo/normal/roughness/metalness/emissive/alpha per pixel and
   the engine does the lighting. This is how an agent shades a Moon procedurally, without
   stuck-on spheres.
4. **Geometry.** All primitives get UVs and tangents. Add custom geometry (vertex/index
   arrays from JS), GPU instancing (many copies of one mesh), groups (hierarchical
   transforms), and **static glTF 2.0** (`.glb`/`.gltf`) models from bundle assets,
   including their PBR materials and node hierarchy.
5. **Lighting.** Directional, point, spot, and hemisphere/ambient lights. Shadow maps for
   directional and spot lights with soft filtering. **Image-based lighting** from an
   environment the agent provides: an equirectangular image from the bundle, or a WGSL sky
   function the agent writes. The environment is prefiltered for reflections, and it can
   also be used as the background.
6. **Post-processing as plain parameters**, all off or neutral by default: exposure,
   tone mapping (`none | neutral | aces | agx | reinhard`, default `neutral`, which is
   Khronos PBR Neutral and keeps authored colors faithful), bloom (threshold, strength,
   radius), and fog (color, density or near/far).
7. **Placement without math.** Orthographic and perspective cameras. `camera.fit(target, padding)`
   frames meshes or bounds. Pixel↔world helpers (`ctx.pixelToWorld(x, y, depth)`,
   `ctx.worldPerPixel(depth)`) take widget pixel coordinates, so an agent never derives FOV math
   (Opus hand-derived `HALF_H` in `lunar-observatory`).
8. **Feedback for agents.** `widget preview` (CLI + MCP) reports factual 3D diagnostics in
   the JSON report:
   - WGSL compile errors with line/column mapped back to the agent's own hook source
   - an unknown or misspelled prop, with the closest valid name
   - meshes fully outside the view frustum, and the camera inside a mesh
   - a black or near-black frame, or one blown out to white (luminance histogram)
   - NaN/Inf in transforms
   - asset load failures with the path
   - triangle count and GPU time

   Diagnostics are facts, never style advice.
9. **Familiar names.** Props use the names models already know from three.js /
   react-three-fiber: `color`, `metalness`, `roughness`, `emissive`, `emissiveIntensity`,
   `opacity`, `transparent`, `side`, `map`, `normalMap`, `roughnessMap`, `metalnessMap`,
   `emissiveMap`, `aoMap`, `envMap`, `castShadow`, `receiveShadow`. Existing names stay
   as aliases (`metallic`, `rotationDeg`). Every v0.1.0 widget keeps loading and rendering,
   though not pixel-identically (see success criterion 2).
10. **Agent-facing docs as part of the engine.** `sdk_widget.d.ts` has JSDoc on every 3D
    prop: units, range, default, one-line meaning. `sdk_guide.md` gets a 3D section:
    coordinate system and units, the full WGSL hook contract with exact struct fields, one
    minimal complete example, and the diagnostics list. MCP resources serve the same text.

## Non-goals (v0.2.0)

- Motion of any kind: frame loop, per-frame callbacks, glTF animation, skinning, morph targets (v0.3.0).
- Zero-copy GPU sharing. Static frames keep the existing readback path (v0.3.0, where it matters).
- A three.js / WebView2 path for 3D. The user rejected shortcuts; this is native only.
- Physics, ray-traced or path-traced rendering, a scene editor UI, non-Windows backends.
- Pointer picking / raycast hit-testing on 3D meshes (v0.3.0, with interaction).

## Anti-goals (failure even if it "works")

- **Any aesthetic preset**: named materials, lighting rigs, environment images shipped in
  the binary, color themes, "looks". Defaults are neutral or off; no hidden lights or tints.
- Silent fallbacks that hide agent mistakes (unknown primitive → cube, bad color → white,
  missing texture → nothing). Each one must produce a diagnostic.
- An API that needs math or rendering knowledge to get a first correct frame.
- v0.1.0 widgets failing to load or render, or losing the zero-idle-CPU / memory-soak guarantees. (Looking different is accepted.)
- A second legacy render path kept around for old widgets.

## Constraints

- Windows only, `wgpu` 30 on DX12, rendering into the existing D2D/Composition pipeline
  (`d2d_headless.rs` Canvas3d node → BGRA readback → D2D bitmap).
- One exe. Current release is 11.4MB, and the budget for this work is **≤ +4MB**. Decode
  textures through WIC (already used for `<img>`) instead of adding the `image` crate. The
  `gltf` crate is acceptable; turn off its default features we don't need.
- Assets load only from inside the widget bundle, through the existing confined path
  resolution (path traversal rejected, like `<img>`). Asset size limits: per texture
  ≤ 4096² and the whole bundle ≤ the existing `.liup` limit.
- WGSL hooks are agent code running on the GPU. Validate them inside a wgpu error scope
  (as `<shader>` does today), cache by hash (`MAX_CACHED_SHADERS`), and never let a bad
  hook crash the daemon. A failed hook renders a magenta diagnostic fill for that mesh only.
- Memory: a renderer soak test (repeated renders with textures, glTF, shadows, IBL) must stay
  flat, like the existing `soak_test_repeated_renders_reuse_memory_cleanly`. GPU resources
  (textures, prefiltered env maps) are cached per widget and dropped when the widget is removed.
- Performance target for a static frame at 440×240 on the dev GPU (RTX 4060), with
  shadows + IBL + bloom: render + readback ≤ 8ms. The first render with a new environment
  (prefiltering) may take ≤ 150ms.

## Approaches considered

1. **Upgrade our own wgpu renderer.** Chosen. Native, small binary, full control,
   fits the existing pipeline. It costs the most code.
2. **Embed an existing Rust engine** (Bevy, three-d). Dropped. Bevy multiplies binary
   size, three-d is OpenGL and doesn't match DX12, and agents know these APIs less well
   than three.js.
3. **WebView2 + three.js for 3D widgets.** Rejected by the user as a shortcut: around
   50–100MB per widget and not native.

## API shape (decided parts)

The JSX surface stays `<canvas3d>` / `<scene3d>` / `<shader>`, plus the `draw(ctx)` recorder.
The new pieces are illustrative here. Exact field names are fixed in `sdk_widget.d.ts` during
planning and follow the three.js names above.

```tsx
<canvas3d width={440} height={240}
  camera={{ position: [0, 0, 6], fov: 30 }}              // or { type: "orthographic", ... }
  environment={{ wgsl: SKY_FN, background: true }}        // or { map: "assets/sky.png" }
  toneMapping="neutral" exposure={1}
  bloom={{ threshold: 0.9, strength: 0.6, radius: 0.4 }}
  draw={(ctx) => {
    ctx.light("directional", { position: [5, 3, 4], intensity: 3, castShadow: true });
    const p = ctx.pixelToWorld(104, 116, 0);             // widget px → world at z=0
    ctx.sphere({ position: p, radius: 0.9, segments: 96,
      material: { roughness: 1, wgsl: MOON_SURFACE } });  // per-pixel surface hook
    ctx.model("assets/telescope.glb", { position: [2, -1, 0], scale: 0.5, castShadow: true });
    ctx.instances("icosphere", starTransforms, { emissive: "#fff", emissiveIntensity: 4 });
    ctx.group({ rotation: [0, 20, 0] }, () => { /* children inherit transform */ });
  }} />
```

**WGSL surface hook contract.** The engine prepends the struct definitions and a
math-utility library, then calls the agent's function:

```wgsl
// provided by engine
struct SurfaceIn  { world_pos: vec3f, normal: vec3f, tangent: vec4f, uv: vec2f,
                    view_dir: vec3f, time: f32, params: array<vec4f, 4> };
struct Surface    { albedo: vec3f, alpha: f32, normal: vec3f, roughness: f32,
                    metalness: f32, emissive: vec3f, ao: f32 };
fn default_surface(s: SurfaceIn) -> Surface;   // the mesh's standard material at this pixel
// agent writes
fn surface(s: SurfaceIn) -> Surface { ... }
```

The utility library is math, not looks: hash, value/gradient/simplex noise (2D/3D), fbm,
voronoi/cellular, `perturb_normal(height_fn)` helpers, color-space conversion. These are what
weaker models most often get wrong when writing from scratch. `params` carries up to 16 floats
from JS (`material.uniforms`). `time` is the render timestamp in seconds. In v0.2.0 it changes
only when the widget re-renders.

The existing fullscreen `<shader>` keeps its contract unchanged.

## Hooks for v0.3.0 (must not be blocked)

- The scene spec is fully declarative and serializable (protocol `Scene3dSpec`), so a frame
  loop can re-run only the `draw` recorder and re-render.
- `time` already exists in every hook.
- GPU resources are cached by content hash and survive across renders (needed at 60fps).
- The renderer owns one shared `wgpu::Device` for all widgets (already true via the lazy slot
  in `d2d_headless.rs`).

## Success criteria

1. All correctness bugs fixed, each covered by a test.
2. **No legacy mode (user decision: one engine).** v0.1.0 widgets still load and render
   without errors, but may look different under the corrected engine. The three existing 3D
   examples (`orbital-3d`, `shader-aurora`, `lunar-observatory`) are re-tuned to the new
   engine. Workaround hacks like `scale: [1,1,-1]` get removed, and the examples are
   re-checked by eye.
3. **Blank-canvas agent eval.** Run fresh agents with only the SDK docs and a one-line
   blank-canvas brief ("make a 3D desktop widget you're proud of; verify it with preview"):
   one strong model (Opus 5.5) and one weaker model (`musaddiqr/kn/muse-ember-1-0:max` via OpenCode `delegate_task`). Pass when both produce a widget that compiles, has zero error
   diagnostics, and isn't black/blown out on the first or second preview round, and when a
   human judges the Opus result to be clearly a real 3D render (lit, shaded, with depth),
   not flat primitives. Record failures as engine/doc fixes, not as prompt tweaks.
4. Binary ≤ 15.4MB. Soak tests flat. Zero idle CPU unchanged.

## Calls made during review (proposals, correct if wrong)

- **Light units are physical, as in three.js r155+.** Directional intensity is in lux, point and spot intensity in candela with inverse-square falloff (plus an optional `distance` cutoff). Exposure defaults to 1. The point is that agents' three.js habits produce correct frames here.
- **The recorder's hidden defaults go too.** The `ambientIntensity` default of 0.35 becomes 0. The default mesh color `#ff5a36` becomes white, which is three.js's `MeshStandardMaterial` default. Like the injected lights, both are tints the agent never asked for.
- **Placement runs in two places.** `ctx.pixelToWorld` / `ctx.worldPerPixel` are plain JS math against the camera already set on the recorder, so the agent must call `ctx.camera(...)` first; otherwise it gets a diagnostic. `camera.fit(...)` is declarative and resolves in Rust after assets load, because glTF bounds only exist there. Calling `pixelToWorld` on a camera that uses `fit` produces a diagnostic instead of a silently wrong answer.
- **Diagnostics get their own field in the preview report.** A new `diagnostics: [{ severity: "error"|"warning", code, message, hint, source? }]`. The existing `warnings: string[]` stays as it is for compatibility. Hint text says how to fix the problem, e.g. `unknown prop "metalic" — did you mean "metalness"?`.
- **three.js semantics for the familiar names (planning call).**
  - `rotation` is in radians with XYZ Euler order, as in three.js. `rotationDeg` stays in degrees. In v0.1.0 `rotation` was a degrees alias, but none of the examples use it.
  - `fov` is the vertical field of view in degrees.
  - Material defaults match `MeshStandardMaterial`: `color` white, `roughness` 1, `metalness` 0.
  - `castShadow` / `receiveShadow` default to false.
  - `opacity < 1` enables transparency automatically. This deviates from three.js, so a forgotten `transparent: true` can't silently do nothing.
- **3D asset references accept only `asset://` and `data:` URIs (planning call).** Any other string (absolute path, UNC, `http:`) is rejected with a diagnostic. This is the trust boundary, since asset props come from agent-written JS.
- **Eval models (user decision).** Opus 5.5 (Claude), plus model `musaddiqr/kn/muse-ember-1-0:max` (that is the full model name) via the OpenCode provider as the weaker model. The user is the human judge.

## Left to the builder

Render-graph structure and pass order; uniform/bind-group layouts; the shadow technique
(cascades or not, PCF vs PCSS); IBL prefilter method and resolution; bloom algorithm; the
exact JSDoc wording; how diagnostics are computed (e.g. luminance from the readback buffer);
splitting `wgpu_3d.rs` into modules; test fixtures. Keep v0.1.0 JSON compatibility in
`lightitup-protocol` (add fields with `#[serde(default)]`, keep aliases).
