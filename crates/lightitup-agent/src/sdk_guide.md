# LightItUp Agent Co-Design Guide

1. **Zero Aesthetic or Aspect-Ratio Lock-In:** Widgets start completely transparent (`background` unset unless specified). Never default blindly to a landscape card — pick whatever silhouette fits the idea:
   - **Cardless floating 3D object** directly on the desktop wallpaper (`backdrop = "none"`, `click_through = "transparent"`, `ctx.clear(null)`, no root `background` or border — e.g. a `260×260` sculpture, dial, or diorama floating in open air).
   - **Tall vertical wallpaper rail** (e.g. `320×780` zero-card Rainmeter-style weather/calendar/system column using `textShadow`).
   - **Ultra-wide dock / ticker strip** (e.g. `640×88`), **compact square badge** (`180×180`), or **frosted split card** (`backdrop = "frosted"`).
2. **Widget Bundle Layout & `widget.toml` Manifest Schema** (self-contained — no need to inspect external examples):
   Each widget is a folder with `widget.toml` + its entry file (default `src/widget.tsx`), plus optional `assets/` (for `asset://` images/HDRIs/glTF) and `fonts/` (private `.ttf`/`.otf` fonts auto-loaded for the widget).

```toml
id = "my-widget"                  # required, unique slug (a-z, 0-9, -, _)
name = "My Widget"                # required display name
version = "0.2.0"                 # optional (default "0.1.0")
runtime = "js"                    # "js" (default) | "process" | "declarative" | "webview"
entry = "src/widget.tsx"          # required relative path
groups = ["desktop"]              # optional group tags for batch show/hide/toggle

[window]
width = 280                       # required > 0 (any shape: square, tall, wide, or card)
height = 280                      # required > 0
dynamic_size = false              # true auto-fits content; false locks to width x height
monitor = "primary"               # "primary" or 0-based monitor index
anchor = "top-right"              # top-left|top|top-right|left|center|right|bottom-left|bottom|bottom-right
self_anchor = ["100%", "0%"]      # ["0%"|"50%"|"100%"|px, ...]
offset = [-24, 24]                # [dx, dy] in px
layer = "desktop"                 # "desktop" | "normal" | "topmost" | "stay_topmost"
click_through = "transparent"     # "transparent" (default) | "never" | "always"
backdrop = "none"                 # "none" (default, transparent) | "frosted" | "acrylic" | "mica"
snap_edges = true
keep_on_screen = true
pause_on_fullscreen = true

# Optional datasources (`useSource(topic)` reads them):
[[sources]]
id = "time"
kind = "builtin"                  # builtin | http | fs | stream | shm | command | script
topic = "system.time"             # builtin topics listed in SourceTopic (widget.d.ts)
interval_ms = 1000                # poll interval; e.g. 100-500 for smooth 3D motion

# Optional actions (`useAction(id)` invokes them):
[[actions]]
id = "toggle_mute"
kind = "builtin"                  # builtin | fs | http | command | emit | process
op = "audio.toggle_mute"

[permissions]
sources = ["system.time"]         # declare subscribed topics; add network/fs_read/fs_write as needed
actions = ["toggle_mute"]         # optional: restrict to listed [[actions]] ids (omit to allow declared actions)
```

3. **Authoring (`src/widget.tsx`):** Export a default function component in `.tsx`/`.jsx`/`.js`. Keep widget helpers in the single entry file (no runtime module loader for relative `import`s). **All hooks (`useSource`, `useState`, `usePersistedState`, `useAction`, `useTheme`, `useConfig`) are ambient globals — do NOT write `import` statements for them.**
   - Minimal file skeleton:
     ```tsx
     export default function MyWidget() {
       const time = useSource("system.time");
       return <div style={{ width: 280, height: 280, display: "flex", flexDirection: "column" }}><span>{time.timeHms}</span></div>;
     }
     ```
   - 2D Elements: `<div>`, `<span>`, `<p>`, `<canvas>`, `<svg>`, `<img />`, `<slider />`, `<input />`.
   - 3D (`wgpu` DX12): `<canvas3d width={W} height={H} draw={(ctx) => ...} />` (see **3D** below), plus `<shader wgsl="..." time={...} uniforms={[...]} audioBands={[...]} />` for fullscreen WGSL backgrounds.
   - 2D Layout & CSS Notes: Always set explicit `display: "flex"` + `flexDirection: "column" | "row"` on containers, and give empty bar tracks explicit `width` and `height` so Taffy does not collapse them to `0px`. `padding`/`margin` accept numbers, `[v, h]`, `[t, r, b, l]`, or CSS strings like `"6px 12px"`. Typography props (`color`, `fontSize`, `fontFamily`, `fontWeight`, `letterSpacing`, `lineHeight`, `textShadow`) set on a parent `<div>` inherit onto child text nodes. `background` supports solid colors and `linear-gradient(...)` — CSS `radial-gradient(...)` is **not** supported (use `<canvas>` `ctx.radialGlow` or a `<shader>` instead). `overflow: "hidden"` respects `borderRadius` for rounded clipping. `<svg d="..." />` (or `path`) draws vector paths cleanly with explicit `stroke`/`fill`/`strokeWidth` in `style`.
   - Interactive Controls: Attach `onClick`, `onWheel` (`ev.delta` is `±120` per detent, coalesced under fast scrolling), `onDrag` (`ev.ratio` in `0..1`, with Win32 mouse capture & jump-on-press), or `<slider value={v} min={0} max={100} style={{ color }} onChange={(ev) => ...} />`. For custom horizontal faders, attach `onDrag` directly to the **full-width stationary track** (not only a narrow moving thumb element, or dragging/clicking anywhere along the track won't hit the full range).
   - Desktop Human Controls: End users can drag non-interactive areas of a widget directly to move it (keeping buttons/sliders clickable), drag the `12 px` corners to proportionally scale (`0.4×–2.5×`, sharp native D2D re-render on release), or right-click for **Lock Position & Size**, **Always on Top**, **Reset Size (100%)**, **Reload Widget**, **Edit Mode (Move All)**, **Close Widget**, and **Exit LightItUp** (saved across restarts in `state.json`).
   - Time & Animation Cadence: `Date.now()` works in QuickJS; prefer `Number(useSource("system.time").unixMs || Date.now())` so `--mock system.time=...` produces deterministic preview frames. The component re-runs whenever a subscribed `[[sources]]` topic polls (`interval_ms`) or state changes. For smooth 60fps 3D motion, add `animate` (with optional `fps`) on `<canvas3d>`: a 1-arg `draw={(ctx) => ...}` runs on the **zero-JS uniform fast path** (advancing `s.time` in WGSL hooks, `u.resolution_time.z` in `<shader>`, and glTF animations natively at 60fps with zero QuickJS cost), while a 2-arg `draw={(ctx, frame) => ...}` re-evaluates JSX each frame with `{ time, dt, index }`.
4. **Closed-Loop Verification & Visual Self-Critique:**
   - Run `lightitup widget preview <dir> --out <png> --tree <tree.json> --json`. Add `--frames N --dt S` (up to `32` frames) on animated widgets to render a horizontal filmstrip PNG checking motion/keyframe progression across `N` timestamps cleanly. **For frameless/transparent widgets (`backdrop = "none"`, `ctx.clear(null)`), add `--wallpaper`** so you evaluate contrast and glow against the real desktop wallpaper instead of an empty white canvas. For complex mock JSON on Windows PowerShell, pass `--mock @mocks.json` (JSON object `{ "topic": { ... } }`, UTF-8 or UTF-16 with/without BOM) or `--mock system.time=@time.json` to avoid shell quoting issues.
   - **Always inspect `preview.png` directly using your image/file-read tool** (no browser needed!). **`diagnostics: []` is only the floor, NOT the finish line.** Inspect the rendered PNG critically across 2–4+ iterations: check framing, proportions, contrast, alignment, and HUD legibility — never stop on Round 1 just because there are zero compiler errors.
5. **Widget-First Hierarchy & 2D-over-3D Cohesion:**
   - **Widget-First Hierarchy:** A great desktop widget is readable in **0.2 seconds**. Give the primary glanceable readout (clock, track, weather, or core telemetry) real typographic authority in calm negative space — never crush the time/metrics into tiny margins or let bright bloom/grid lines wash over the text.
   - `backdropBlur: "frosted"` blurs the **Windows desktop wallpaper behind the window** (`HostBackdropBrush`), *not* sibling `<canvas3d>` or `<shader>` layers inside the same widget.
   - When overlaying 2D readouts on a full-bleed `<canvas3d>`/`<shader>` scene or directly on a transparent wallpaper (`backdrop = "none"`), avoid slapping a hard-bordered dark box on top of the 3D subject. Prefer **frameless borderless typography with `textShadow`** (e.g. `textShadow: "0 1px 3px rgba(0,0,0,0.8)"`, rendered natively in Direct2D) placed in open negative space or over a subtle edge scrim — or use a clean side-by-side split layout (`flexDirection: "row"`) when framing inside a frosted card.
6. **Built-in OS Actions (`[[actions]]` `kind = "builtin"`):** Prefer native ops over shelling out. Run `lightitup sdk actions` (or inspect `BuiltinActionArgs` in `widget.d.ts` / `render_capabilities`) for exact `args` schemas:
   - Volume: `audio.set_volume` (`{ volume: 0..100 }`), `audio.adjust_volume` (`{ delta?: 5 }`), `audio.toggle_mute` (`{}`)
   - Display: `display.set_brightness` (`{ percent: 0..100 }`), `display.adjust_brightness` (`{ delta?: 10 }`)
   - Media: `media.play_pause`, `media.next`, `media.prev` (`{}`)
   - Radios & OS: `os.wifi_toggle` (`{}`), `os.wifi_set` (`{ enabled: bool }`), `os.bluetooth_toggle` (`{}`), `os.bluetooth_set` (`{ enabled: bool }`), `os.clipboard_set` (`{ text }`), `os.launch` (`{ target }`), `os.empty_recycle_bin` (`{}`), `os.lock` (`{}`)

## 3D (`<canvas3d>`, native wgpu)

Real-time physically based rendering: GGX metal/rough materials, shadows, image-based lighting, bloom, fog, glTF models, procedural mesh builders, and WGSL hooks. Everything is opt-in and nothing is lit by default, so the look is entirely yours. Names and units follow three.js r155+ (`MeshStandardMaterial`, physical lights). Full types are in `widget.d.ts` (`CanvasContext3D`).

**Space & Primitive Axes.** +Y is up, right-handed, units are world units. Every primitive fits a 1×1×1 box centered on its position: `torus`, `ring` (`innerRadius`, `radius`/`outerRadius`), and `plane` lie in the XY plane facing `+Z`; `cylinder` and `cone` stand vertically along `+Y`. The camera looks from `position` toward `target` (default `[0,0,5]` → origin, `fov` 50°). `Instance3D.color` tints albedo per instance while `emissive` is uniform across an `instances()` batch (split batches for multi-color emissive instances).

**Procedural Sculpting Builders (prefer over stacked spheres/boxes for organic or architectural forms!).**
- `ctx.lathe([[r, y], ...], opts)` — revolved columns, pedestals, chalices, necks (`segments`, `phiStart`, `phiLength`, `capBottom`, `capTop`).
- `ctx.loft([[[x,y,z], ...], ...], opts)` — asymmetric organic sculpting from stacked 3D contour rings (heads, busts, brows, jaws, curved hulls); auto-orients outward winding (`closed`, `capBottom`, `capTop`).
- `ctx.tube([[x,y,z], ...], radiusOrArrayOrFn, opts)` — parallel-transport swept tubes with optional tapering & elliptical cross-sections (`radialSegments`, `radiusY`, `closed`, `caps`) for hair curls, visors, ribbons, cables.
- `ctx.extrude([[x,y], ...], depth, opts)` — concave-safe ear-clipped 2D-to-3D solid extrusion with sharp creased side walls for laurel leaves, crowns, Greek keys, emblems.
- **QuickJS CPU Slice Tip:** All four builders (and `ctx.geometry` when you **omit `normals`**) let native Rust compute smooth vertex normals in microseconds instead of burning QuickJS CPU time on per-vertex normal loops. Keep `jsEvalMs < 40 ms`.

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
struct SurfaceIn { world_pos: vec3f, local_pos: vec3f, normal: vec3f, tangent: vec4f, uv: vec2f,
                   view_dir: vec3f, time: f32, params: array<vec4f, 4> };
struct Surface   { albedo: vec3f, alpha: f32, normal: vec3f, roughness: f32,
                   metalness: f32, emissive: vec3f, ao: f32 };
fn default_surface(s: SurfaceIn) -> Surface;   // the mesh's standard material at this pixel (linear colors)
// you write:
fn surface(s: SurfaceIn) -> Surface { var o = default_surface(s); /* change o */ return o; }
```

`params` holds the mesh's `uniforms` (16 floats). `time` is seconds. Use `s.local_pos` (object space) when you want procedural marble/wood textures to stick to a rotating/swaying mesh, and `s.world_pos` for world-aligned grids/patterns. Colors are linear: use `srgb_to_linear()` for hex-picked colors; `default_surface(s)` already puts the mesh's `color` into `o.albedo` (multiply `o.albedo` to preserve `color`, or overwrite it directly). For alpha-masked/translucent surface hooks (`o.alpha < 1.0`), set `transparent: true` on the mesh. **Important:** `Surface` has `emissive: vec3f` only (there is **no** `emissiveIntensity` field inside WGSL `Surface` — multiply `o.emissive` directly for HDR bloom > `1.0`).

**Fullscreen `<shader>` / `ctx.shader(wgsl, opts)` Contract.** Separate from 3D `surface()` hooks, fullscreen shaders run over the viewport with the **same built-in WGSL math library (`hash21`, `fbm2`, `voronoi2`, `srgb_to_linear`, `rotate2`, etc.)** plus:
```wgsl
struct LightItUpUniforms {
  resolution_time: vec4<f32>, // (width, height, time_sec, aspect)
  params0: vec4<f32>,         // uniforms[0..3]
  params1: vec4<f32>,         // uniforms[4..7]
  fft: array<vec4<f32>, 4>,   // 16 audio bands; read via fft_band(idx: u32) -> f32
};
@group(0) @binding(0) var<uniform> u: LightItUpUniforms;
struct VsOut { @builtin(position) clip_pos: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) ndc: vec2<f32> };
// Pass EITHER a fragment body (e.g. `return vec4<f32>(in.uv, 0.5, 1.0);`)
// OR a full `@fragment fn fs_main(in: VsOut) -> @location(0) vec4<f32> { ... }`
```

**Built-in WGSL math (surface hooks, sky, and fullscreen `<shader>`/`ctx.shader`).** None of these impose a look:
- Hashes: `hash11(f32)`, `hash21(vec2f)`, `hash22(vec2f)`, `hash31(vec3f)`, `hash33(vec3f)`, all in [0,1].
- Noise: `value_noise2/3` in [0,1]; `gradient_noise2/3` and `simplex2/3` in ≈[-1,1].
- `fbm2(p, octaves)` and `fbm3(p, octaves)` in ≈[-1,1] (simplex based; remap with `n * 0.5 + 0.5` for [0,1]).
- `voronoi2(p)` and `voronoi3(p)` return `vec2f(F1, F2)`.
- `srgb_to_linear(vec3f)`, `linear_to_srgb(vec3f)`, `remap(v, a, b, c, d)`, `rotate2(p, angle)`.
- `perturb_normal(n, world_pos, height, strength)` gives a bump from any height field. Keep procedural height low-frequency with `strength` ≈ `0.02–0.08` (high-frequency noise speckles via screen derivatives; for crisp micro-detail, use object-space finite differences). Call outside per-pixel branches.
- `tbn_normal(n, tangent, ts_normal)`.

**Interactive Orbit Camera & 3D Picking.** Set `orbit` (`<canvas3d orbit ... />` or `ctx.orbit(true)`) for zero-latency native drag-rotate (yaw/pitch around `camera.target`) and scroll-wheel zoom. Attach `onMeshClick` / `onMeshHover` on `<canvas3d>` or per-mesh `onClick` / `onHover` on any mesh options to receive raycast `PickHit3D` (`{ key, meshIndex, instanceIndex, distance, point, normal }`).

**Assets.** Use `asset://<path under the widget's assets/ folder>` or `data:` URIs only. Formats: textures PNG/JPG; environments `.hdr`/PNG/JPG; glTF 2.0 `.glb`/`.gltf` with hierarchical node TRS animations, linear-blend skeletal skinning, and morph targets (`animation`, `animationTime`, `animationSpeed`, `animationLoop`, `morphWeights`). Draco mesh compression is not supported yet.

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
| `no_light` / `frame_black` | Add a light, environment, ambient, or emissive. Check light position → target. (Measures opaque `<canvas3d>` pixels only; transparent desktop background is ignored.) |
| `frame_blown_out` | Lower intensities or `exposure` (ignore for deliberately white subjects). |
| `mesh_outside_view` | Move the mesh or camera, or use `camera.fit`. |
| `camera_inside_mesh` | Move the camera out (or use `side: "back"` for rooms). |
| `camera_not_set` / `canvas_size_unknown` / `pixel_to_world_with_fit` | Call `ctx.camera` first, give `<canvas3d>` width/height, and don't combine with `fit`. |
| `too_many_lights` / `too_many_shadow_casters` / `too_many_instances` / `unsupported_shadow` | Stay within 8 lights, 2 shadow casters (directional/spot), and 16384 instances. |
| `gpu_unavailable` | No usable GPU. The 2D parts still render. |
