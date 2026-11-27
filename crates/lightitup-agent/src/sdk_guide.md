# LightItUp Agent Co-Design Guide

1. **Zero Aesthetic Lock-In:** Widgets start completely transparent (`background` unset unless specified). Design minimal floating typography, frosted glass cards, terminal HUDs, or `<canvas>` vector gauges freely.
2. **Authoring:** Export a default function component in `.tsx`/`.jsx`/`.js`:
   - 2D Elements: `<div>`, `<span>`, `<p>`, `<canvas>`, `<svg>`, `<img />`, `<slider />`, `<input />`.
   - 3D (`wgpu` DX12): `<canvas3d width={W} height={H} draw={(ctx) => ...} />` (see **3D** below), plus `<shader wgsl="..." time={...} uniforms={[...]} audioBands={[...]} />` for fullscreen WGSL backgrounds.
   - Styling: Mix utility classes (`className="flex flex-col gap-2 p-4 rounded-2xl bg-black/60"`) and CSS-like `style={{ ... }}` (gradients, `_hover`, springs). Inline `style` overrides `className`.
   - Data: Read live or mocked topics with `useSource("system.time")`, `useSource("system.cpu")`, etc.
3. **Closed-Loop Verification:** Always run `lightitup widget preview <dir> --out <png> --tree <tree.json> --json` (with `--mock` overrides for edge cases) and inspect the PNG + `clippedNodes` before presenting to the user.
4. **Compositing & 2D-over-3D Cohesion:**
   - `backdropBlur: "frosted"` blurs the **Windows desktop wallpaper behind the window** (`HostBackdropBrush`), *not* sibling `<canvas3d>` or `<shader>` layers inside the same widget.
   - When overlaying 2D readouts on a full-bleed `<canvas3d>`/`<shader>` scene or directly on a transparent wallpaper (`backdrop = "none"`), avoid slapping a hard-bordered dark box on top of the 3D subject. Prefer **frameless borderless typography with `textShadow`** (e.g. `textShadow: "0 1px 3px rgba(0,0,0,0.8)"`, rendered natively in Direct2D) placed in open negative space or over a subtle edge scrim — or use a clean side-by-side split layout (`flexDirection: "row"`) when framing inside a frosted card.
5. **Built-in OS Actions (`[[actions]]` `kind = "builtin"`):** Prefer native ops over shelling out: `audio.set_volume`, `audio.adjust_volume`, `audio.toggle_mute`, `display.set_brightness`, `display.adjust_brightness`, `media.play_pause`, `media.next`, `media.prev`, `os.wifi_toggle`, `os.wifi_set`, `os.bluetooth_toggle`, `os.bluetooth_set`, `os.clipboard_set`, `os.launch`, `os.empty_recycle_bin`, `os.lock`.

## 3D (`<canvas3d>`, native wgpu)

Real-time physically based rendering: GGX metal/rough materials, shadows, image-based lighting, bloom, fog, glTF models, and WGSL hooks. Everything is opt-in and nothing is lit by default, so the look is entirely yours. Names and units follow three.js r155+ (`MeshStandardMaterial`, physical lights). Full types are in `widget.d.ts` (`CanvasContext3D`).

**Space.** +Y is up, right-handed, units are world units. Every primitive fits a 1×1×1 box centered on its position. The camera looks from `position` toward `target` (default `[0,0,5]` → origin, `fov` 50°).

**Minimal scene:**

```tsx
<canvas3d width={320} height={200} draw={(ctx) => {
  ctx.camera([0, 1, 4], [0, 0, 0], { fov: 40 });
  ctx.light("directional", { position: [3, 5, 4], intensity: 3, castShadow: true });
  ctx.ambient("#ffffff", 0.3);
  ctx.sphere({ radius: 0.8, color: "#c8c8c8", roughness: 0.4, castShadow: true });
  ctx.plane({ rotation: [-Math.PI / 2, 0, 0], width: 6, height: 6, position: [0, -0.8, 0], receiveShadow: true });
}} />
```

**Placement in widget pixels.** Call `ctx.camera(...)` first. Then `ctx.pixelToWorld(x, y)` returns the world point under widget pixel (x, y) on the plane through `target`, and `ctx.worldPerPixel()` converts pixel sizes, for example `radius: 40 * ctx.worldPerPixel()`. `camera: { fit: true }` (or `fit: { targets: ["key"] }`) frames meshes automatically.

**Light.** Lights use physical units, like three.js: directional ≈ 1–5, point/spot ≈ 5–50 at a few units away (inverse-square falloff), ambient/hemisphere ≈ 0.2–1. Metals reflect their surroundings, so give them `ctx.environment({...})`. Tone mapping defaults to `neutral`; use `exposure` to brighten or darken.

**Environment (IBL).** `ctx.environment({ map: "asset://sky.hdr" })` takes an equirectangular `.hdr`/`.png`/`.jpg`. `ctx.environment({ wgsl })` takes a procedural sky instead. Add `background: true` to show the environment behind the scene; otherwise the desktop stays transparent.

```wgsl
fn sky(dir: vec3f) -> vec3f { /* linear HDR radiance for world direction `dir` (+Y up) */ }
```

**Surface hook.** Per-mesh `wgsl` (or `material: { wgsl }`) computes the surface per pixel, and the engine does all the lighting. These structs are provided:

```wgsl
struct SurfaceIn { world_pos: vec3f, normal: vec3f, tangent: vec4f, uv: vec2f,
                   view_dir: vec3f, time: f32, params: array<vec4f, 4> };
struct Surface   { albedo: vec3f, alpha: f32, normal: vec3f, roughness: f32,
                   metalness: f32, emissive: vec3f, ao: f32 };
fn default_surface(s: SurfaceIn) -> Surface;   // the mesh's standard material at this pixel (linear colors)
// you write:
fn surface(s: SurfaceIn) -> Surface { var o = default_surface(s); /* change o */ return o; }
```

`params` holds the mesh's `uniforms` (16 floats). `time` is seconds. Colors are linear: use `srgb_to_linear()` for hex-picked colors.

**Built-in WGSL math (hooks and sky).** None of these impose a look:
- Hashes: `hash11(f32)`, `hash21(vec2f)`, `hash22(vec2f)`, `hash31(vec3f)`, `hash33(vec3f)`, all in [0,1].
- Noise: `value_noise2/3` in [0,1]; `gradient_noise2/3` and `simplex2/3` in ≈[-1,1].
- `fbm2(p, octaves)` and `fbm3(p, octaves)` in ≈[-1,1] (simplex based; remap with `n * 0.5 + 0.5` for [0,1]).
- `voronoi2(p)` and `voronoi3(p)` return `vec2f(F1, F2)`.
- `srgb_to_linear(vec3f)`, `linear_to_srgb(vec3f)`, `remap(v, a, b, c, d)`, `rotate2(p, angle)`.
- `perturb_normal(n, world_pos, height, strength)` gives a bump from any height field. Call it outside per-pixel branches.
- `tbn_normal(n, tangent, ts_normal)`.

**Assets.** Use `asset://<path under the widget's assets/ folder>` or `data:` URIs only. Formats: textures PNG/JPG; environments `.hdr`/PNG/JPG; models `.glb`/`.gltf`, static only (animations, skins and Draco are not supported).

**Diagnostics.** `widget preview --json` and the MCP preview return a `diagnostics` list. Fix every `error`; read every `warning`:

| code | fix |
|---|---|
| `wgsl_compile_error` | Fix the quoted line in your hook (the line numbers are yours). |
| `unknown_prop` | Use the suggested name. |
| `invalid_value` | Pass a finite number / [x, y, z] / a listed option. |
| `invalid_color` | Use a CSS color. |
| `unknown_primitive` | Use a listed primitive, `ctx.geometry`, or `ctx.model`. |
| `asset_path_rejected` / `asset_not_found` | Put the file under `assets/` and reference it as `asset://…`. |
| `asset_decode_failed` / `texture_too_large` | Use a valid PNG/JPG/HDR/GLB, ≤ 4096 px. |
| `gltf_unsupported_extension` / `gltf_feature_ignored` | Re-export without Draco; models are static. |
| `no_light` / `frame_black` | Add a light, environment, ambient, or emissive. Check light position → target. |
| `frame_blown_out` | Lower intensities or `exposure` (ignore for deliberately white subjects). |
| `mesh_outside_view` | Move the mesh or camera, or use `camera.fit`. |
| `camera_inside_mesh` | Move the camera out (or use `side: "back"` for rooms). |
| `camera_not_set` / `canvas_size_unknown` / `pixel_to_world_with_fit` | Call `ctx.camera` first, give `<canvas3d>` width/height, and don't combine with `fit`. |
| `too_many_lights` / `too_many_shadow_casters` / `too_many_instances` / `unsupported_shadow` | Stay within 8 lights, 2 shadow casters (directional/spot), and 16384 instances. |
| `gpu_unavailable` | No usable GPU. The 2D parts still render. |
