# LightItUp Widget Showcase

**Native Windows 2D Direct2D + Lazy Zero-Copy 3D `wgpu` DX12 PBR & WGSL Shaders**

Every widget below is a real bundle from [`examples/`](../examples). Each preview was rendered headlessly by the same Direct2D + `wgpu` DX12 pipeline that draws the widget on your desktop.

[← README](../README.md) · [Changelog](../CHANGELOG.md) · [Gallery](#live-widget-showcase-gallery) · [2D + 3D Reference](#2d--3d-canvas--wgsl-reference) · [Headless Verification](#discover-and-verify-headlessly) · [Launch & Releases](#launch-the-live-interactive-showcase)

---

## Live Widget Showcase Gallery

| Widget | Runtime | Size | Capabilities |
| --- | --- | --- | --- |
| [`lunar-observatory`](#lunar-observatory--lunar-observatory) | `js` | 440 × 232 | 3D `wgpu` DX12 PBR · WGSL Surface & Sky · Direct2D |
| [`orbital-3d`](#orbital-3d--orbital-3d-gyroscope) | `js` | 380 × 220 | 3D `wgpu` DX12 PBR · IBL · Orbit · Direct2D |
| [`shader-aurora`](#shader-aurora--aurora-wgsl-shader) | `js` | 360 × 148 | WGSL Fragment Shader · WASAPI FFT |
| [`atelier-desk`](#atelier-desk--atelier-desk) | `js` | 780 × 324 | 2D Direct2D · FS Markdown Tasks |
| [`mist-suite`](#mist-suite--mist-desktop-suite) | `js` | 480 × 840 | 2D Direct2D · `textShadow` · OS Radio & Volume Controls |
| [`media-pill`](#media-pill--media--audio-pill) | `js` | 360 × 136 | 2D Direct2D · WASAPI FFT · SMTC |
| [`minimal-clock`](#minimal-clock--minimal-clock) | `js` | 360 × 176 | 2D Direct2D |
| [`python-monitor`](#python-monitor--python-gpu-monitor) | `process` | 280 × 104 | Python NDJSON |

### `lunar-observatory` · Lunar Observatory

<img src="../examples/lunar-observatory/preview.png" alt="Lunar Observatory widget: real-time physically lit 3D cratered moon over a WGSL starfield sky alongside phase name, illumination percentage, lunation age, and timeline" width="440" />

Computes today's lunar cycle from `system.time`, lights a 3D sphere with real directional sunlight at the lunation angle, sculpts Voronoi craters and `fbm3` basalt maria inside a per-mesh WGSL `fn surface(s: SurfaceIn)` hook, and composites it over a twinkling `SKY_WGSL` starfield sky with a hemisphere toggle (`N · HEMI` / `S · HEMI`).

- **Runtime:** `js` · **Size:** 440 × 232 · **Groups:** `desktop`, `3d`
- **Capabilities:** `3D wgpu DX12`, `WGSL Surface Hook`, `WGSL Sky Shader`, `2D Direct2D`
- **Sources:** `system.time`
- **Files:** [`widget.toml`](../examples/lunar-observatory/widget.toml) · [`src/widget.tsx`](../examples/lunar-observatory/src/widget.tsx)

### `orbital-3d` · Orbital 3D Gyroscope

<img src="../examples/orbital-3d/preview.png" alt="Orbital 3D Gyroscope widget: coral metallic torus, ice-blue wireframe torus and white octahedron core beside a clock, GPU name, CPU and VRAM readout" width="380" />

Metallic PBR torus gyro rings, a wireframe ring, an emissive octahedron core, and an orbiting satellite sphere lit by physical directional + point lights and a WGSL studio reflection environment on `wgpu` DX12. Paired with a DirectWrite clock, GPU adapter, CPU, and VRAM readout. Drag the 3D stage to orbit.

- **Runtime:** `js` · **Size:** 380 × 220 · **Groups:** `desktop`, `3d`
- **Capabilities:** `3D wgpu DX12 PBR`, `WGSL IBL`, `2D Direct2D`
- **Sources:** `system.time`, `system.cpu`, `system.gpu`
- **Files:** [`widget.toml`](../examples/orbital-3d/widget.toml) · [`src/widget.tsx`](../examples/orbital-3d/src/widget.tsx)

### `shader-aurora` · Aurora WGSL Shader

<img src="../examples/shader-aurora/preview.png" alt="Aurora WGSL Shader widget: teal-to-coral aurora band behind CPU percentage and time" width="360" />

A full-bleed WGSL fragment shader: a teal-to-coral aurora band animated by `u.resolution_time.z`, warmed by CPU load in `u.params0.x` and rippled by `fft_band(1u)` / `fft_band(5u)` from the WASAPI loopback FFT. A DirectWrite HUD sits cleanly on top.

- **Runtime:** `js` · **Size:** 360 × 148 · **Groups:** `desktop`, `3d`
- **Capabilities:** `WGSL Fragment Shader`, `3D wgpu DX12`, `WASAPI FFT`
- **Sources:** `system.time`, `system.cpu`, `audio.fft`
- **Files:** [`widget.toml`](../examples/shader-aurora/widget.toml) · [`src/widget.tsx`](../examples/shader-aurora/src/widget.tsx)

### `atelier-desk` · Atelier Desk

<img src="../examples/atelier-desk/preview.png" alt="Atelier Desk widget: large thin clock, per-core CPU histogram, system load sparklines and a Markdown task list" width="780" />

A frosted desk console with a thin display clock, a per-core CPU histogram with the peak core highlighted, CPU and memory sparklines with network throughput, and a task list read from [`notes.md`](../examples/atelier-desk/notes.md). Click a task to toggle it on disk through the `toggle_todo` action.

- **Runtime:** `js` · **Size:** 780 × 324 · **Groups:** `desktop`, `showcase`
- **Capabilities:** `2D Direct2D`, `FS Markdown Tasks`
- **Sources:** `system.time`, `system.cpu`, `system.memory`, `system.network`, `todos` (`fs` · `markdown-tasks`)
- **Files:** [`widget.toml`](../examples/atelier-desk/widget.toml) · [`src/widget.tsx`](../examples/atelier-desk/src/widget.tsx) · [`notes.md`](../examples/atelier-desk/notes.md)

### `mist-suite` · Mist Desktop Suite

<img src="../examples/mist-suite/preview.png" alt="Mist Desktop Suite widget: frameless transparent weather forecast, calendar, Recycle Bin counter, quick Wi-Fi/BT/brightness/volume toggles, and mirrored upload/download traffic chart" width="280" />

A Rainmeter-inspired zero-card transparent desktop overlay using Direct2D `textShadow` legibility, a 5-day Open-Meteo weather forecast with vector cloud icons, a live calendar, Recycle Bin launcher, interactive Wi-Fi / Bluetooth / brightness / volume quick toggles, hairline CPU/RAM/GPU meters, and a mirrored UP/DOWN network graph.

- **Runtime:** `js` · **Size:** 480 × 840 · **Groups:** `desktop`, `minimal`
- **Capabilities:** `2D Direct2D`, `textShadow`, `OS Radio & Audio Actions`, `HTTP Weather`
- **Sources:** `system.time`, `system.cpu`, `system.memory`, `system.gpu`, `system.network`, `os.recycle_bin`, `os.wifi`, `os.bluetooth`, `display.brightness`, `audio.volume`, `weather.forecast`
- **Files:** [`widget.toml`](../examples/mist-suite/widget.toml) · [`src/widget.tsx`](../examples/mist-suite/src/widget.tsx)

### `media-pill` · Media & Audio Pill

<img src="../examples/media-pill/preview.png" alt="Media and Audio Pill widget: now-playing track, transport controls, volume and FFT bars" width="360" />

A Windows SMTC now-playing pill with album art and play/pause, next and volume actions. Its spectrum bar meter is drawn with `ctx.bars` from the WASAPI FFT.

- **Runtime:** `js` · **Size:** 360 × 136 · **Groups:** `desktop`, `audio`
- **Capabilities:** `2D Direct2D`, `WASAPI FFT`
- **Sources:** `media.now_playing`, `audio.volume`, `audio.fft`
- **Actions:** `play_pause`, `next_track`, `set_vol`, `adj_vol`
- **Files:** [`widget.toml`](../examples/media-pill/widget.toml) · [`src/widget.tsx`](../examples/media-pill/src/widget.tsx)

### `minimal-clock` · Minimal Clock

<img src="../examples/minimal-clock/preview.png" alt="Minimal Clock widget: transparent typographic clock with compact CPU bars" width="360" />

A transparent typographic clock with a compact CPU bar strip. It uses `dynamic_size = true`, so the window auto-fits its content.

- **Runtime:** `js` · **Size:** 360 × 176 · **Groups:** `desktop`, `essentials`
- **Capabilities:** `2D Direct2D`
- **Sources:** `system.time`, `system.cpu`, `system.memory`
- **Files:** [`widget.toml`](../examples/minimal-clock/widget.toml) · [`src/widget.tsx`](../examples/minimal-clock/src/widget.tsx)

### `python-monitor` · Python GPU Monitor

<img src="../examples/python-monitor/preview.png" alt="Python GPU Monitor widget: GPU name with CPU and VRAM line" width="280" />

A Tier-2 polyglot widget with no JavaScript. `widget.py` reads `{"type":"source"}` NDJSON lines on stdin and prints a `{"type":"render","tree":…}` node tree back on stdout.

- **Runtime:** `process` · **Size:** 280 × 104 · **Groups:** `desktop`, `dev-hud`
- **Capabilities:** `Python NDJSON`, `2D Direct2D`
- **Sources:** `system.cpu`, `system.gpu`
- **Files:** [`widget.toml`](../examples/python-monitor/widget.toml) · [`widget.py`](../examples/python-monitor/widget.py)

---

## 2D + 3D Canvas & WGSL Reference

Widgets are TSX modules evaluated in a sandboxed QuickJS runtime. Data comes from `useSource(topic)`; state comes from `useState` / `usePersistedState`; theme tokens come from `useTheme()`. Full typings live in [`sdk_widget.d.ts`](../crates/lightitup-agent/src/sdk_widget.d.ts) (also printed via `lightitup sdk`).

### 2D: `<canvas>` (`CanvasContext2D`, Direct2D)

| Method | Signature |
| --- | --- |
| `rect` | `(x, y, w, h, { fill?, stroke?, strokeWidth? })` |
| `roundRect` | `(x, y, w, h, radius, { fill?, stroke?, strokeWidth? })` |
| `line` | `(x1, y1, x2, y2, { stroke, width? })` |
| `circle` | `(cx, cy, r, { fill?, stroke?, strokeWidth? })` |
| `arc` | `(cx, cy, r, startRad, endRad, { stroke, width?, cap?: "butt" \| "round" })` |
| `bars` | `(x, y, w, h, values[], { fill, gap?, radius? })` |
| `text` | `(x, y, text, { color, size? })` |
| `sparkline` | `(x, y, w, h, values[], { stroke, fill?, width?, dot? })` |
| `radialGlow` | `(cx, cy, rx, ry, { inner?, outer? })` |

### 3D: `<canvas3d>` / `<scene3d>` (`CanvasContext3D`, `wgpu` DX12 `v0.2.0`)

The 3D engine initializes lazily when a widget includes `<canvas3d>`, `<scene3d>`, or `<shader>`. On supported DX12 adapters it renders directly into shared DX12↔D3D11 textures with zero CPU pixel readback (falling back cleanly to CPU composition when needed).

- **Primitives (`Primitive3D`):** `box` (`cube`), `sphere`, `icosphere`, `torus`, `cylinder`, `cone`, `octahedron`, `plane`, `ring`
- **Procedural Builders:** `ctx.lathe(profile, opts)`, `ctx.loft(rings, opts)`, `ctx.tube(points, radiusOrFn, opts)`, `ctx.extrude(poly2d, depth, opts)`, `ctx.geometry({ positions, indices, ... }, opts)`
- **glTF 2.0 / GLB:** `ctx.model("asset://...", { animation, animationTime, animationSpeed, animationLoop, morphWeights, ... })` (supports static meshes, TRS animations, linear-blend skinning, and morph targets)
- **Scene Controls:** `ctx.clear`, `ctx.camera(pos, target?, { type?, fov?, orthoHeight?, fit?, near?, far? })`, `ctx.light("directional"|"point"|"spot"|"hemisphere"|"ambient", opts)` (supports `castShadow` on up to 2 directional/spot lights), `ctx.environment({ map?, wgsl?, intensity?, background? })`, `ctx.fog`, `ctx.bloom({ threshold, strength, radius })`, `ctx.toneMapping`, `ctx.exposure`, `ctx.instances`, `ctx.group`, `ctx.shader`
- **Material Options:** `color`, `metalness`, `roughness`, `emissive`, `emissiveIntensity`, `opacity`, `transparent`, `side`, `map`, `normalMap`, `roughnessMap`, `metalnessMap`, `emissiveMap`, `aoMap`, `castShadow`, `receiveShadow`, `wireframe`, `wgsl`, `uniforms`
- **Animation & Interaction Props on `<canvas3d>`:** `animate`, `fps`, `orbit`, `onMeshClick`, `onMeshHover`, per-mesh `onClick` / `onHover`

```tsx
export default function OrbitalGyro() {
  const time = useSource("system.time") || {};
  const accent = useTheme().accent || "#ff5a36";
  const spin = Number(time.second || 0) * 6;

  return (
    <canvas3d
      width={186}
      height={186}
      orbit
      draw={(ctx) => {
        ctx.clear(null);
        ctx.environment({
          wgsl: "fn sky(d: vec3f) -> vec3f { return mix(vec3f(0.02, 0.025, 0.04), vec3f(0.55, 0.6, 0.7), smoothstep(-0.3, 0.9, d.y)); }",
          intensity: 1.2,
        });
        ctx.ambient("#89b4fa", 0.55);
        ctx.camera([0, 1.35, 3.65], [0, 0, 0], { fov: 40 });
        ctx.light("directional", { position: [4.5, 5.5, 4.0], color: "#ffffff", intensity: 3.0 });
        ctx.light("point", { position: [-3.5, -2.0, 2.5], color: accent, intensity: 18.0 });
        ctx.bloom({ threshold: 0.9, strength: 0.35, radius: 0.6 });

        ctx.torus({ color: accent, rotationDeg: [60, spin, 14], scale: 1.8, metalness: 0.85, roughness: 0.22, segments: 64 });
        ctx.torus({ color: "#7aa2f7", rotationDeg: [-45, -spin * 0.7, 52], scale: 1.4, wireframe: true, segments: 32 });
        ctx.octahedron({ color: "#f6f5f1", emissive: accent, emissiveIntensity: 0.6, scale: 0.58, metalness: 0.45, roughness: 0.2 });
      }}
    />
  );
}
```

### WGSL: Fullscreen `<shader>` & Per-Mesh `material.wgsl` Hooks

`<shader>` wraps a fragment body in `fn fs_main(in: VsOut) -> @location(0) vec4<f32>` (or accepts a full module). Inside `canvas3d`, per-mesh `material.wgsl` exposes `fn surface(s: SurfaceIn) -> Surface` and `environment.wgsl` exposes `fn sky(dir: vec3f) -> vec3f`, with shared helpers (`fbm2`, `fbm3`, `simplex2`, `simplex3`, `voronoi2`, `voronoi3`, `srgb_to_linear`, `rotate2`).

| Surface | Binding | Value |
| --- | --- | --- |
| `<shader>` | `u.resolution_time` | `vec4(width, height, time, aspect)` |
| `<shader>` | `u.params0` / `u.params1` | `uniforms[0..3]` / `uniforms[4..7]` |
| `<shader>` | `u.fft` / `fft_band(i: u32)` | 16 audio bands (`0..15`) |
| `material.wgsl` | `s` (`SurfaceIn`) | `world_pos`, `local_pos`, `normal`, `uv`, `time`, `params` |
| `material.wgsl` | `o` (`Surface`) | `albedo`, `alpha`, `normal`, `roughness`, `metalness`, `emissive`, `ao` |

---

## Discover and Verify Headlessly

Humans and agents use the same three surfaces to inspect capabilities and rasterise drafts (single PNG or `--frames N --dt S` animated filmstrips) without placing a window on the desktop:

| Surface | Discover capabilities | Render a draft headlessly |
| --- | --- | --- |
| **MCP** (`lightitup mcp`) | `render_capabilities` returns `canvas2d`, `canvas3d` (builders, lights, hooks, glTF), and `wgslUniforms` | `widget_preview_draft` with `{ dir?, code?, width?, height?, mocks?, theme?, outPath? }` returns a PNG, layout tree, `diagnostics`, and `stats3d` |
| **Codemode** (sandboxed JS) | `engine.render.capabilities()` and `engine.desktop.context().gpu3d` | `engine.widgets.previewDraft({ code, width, height })` |
| **Showcase HTTP** (`127.0.0.1`) | `GET /api/overview` returns `gpu3d`, `sensorsCount`, `daemonStatus`, `examples` | `POST /api/preview/draft` with `{ code, width, height, theme }` |

---

## Launch the Live Interactive Showcase

```powershell
lightitup showcase --open      # starts the daemon if needed and opens http://127.0.0.1:7780/
lightitup showcase --json      # prints { "showcaseUrl": ..., "opened": ... }
```

You can also right-click the system tray icon and choose **Open Widget Showcase**.

The [live console](../showcase/index.html) includes:

- A live engine strip showing PID, working set, active widgets, the `gpu3d` adapter and backend, the 15 OS sensors, and CPU, GPU/VRAM, time, media/volume, and Wi-Fi/BT telemetry
- **Theme Studio** presets plus automatic desktop **Wallpaper** accent detection pushed to every live widget and playground preview
- A gallery of all 8 curated examples with **Deploy Live** / **Stage Hidden** / **Promote** / **Reload** / **Remove**, plus a toggle between `preview.png` and live desktop capture (`/api/widgets/<id>/live.png`)
- A 4-preset TSX playground (*3D PBR Orbital Gyro*, *3D Sculpt & Surface*, *WGSL Fragment Shader*, *2D Frosted Glass + Canvas*) surfacing layout clipping, `diagnostics`, and `stats3d` via `POST /api/preview/draft`

The server binds loopback only (`127.0.0.1`) and rejects `POST` requests from non-loopback `Origin`s. Opening `showcase/index.html` straight from disk falls back to a static offline gallery built from `examples/*/preview.png`.

## Signed Releases

Tagged builds come from [`.github/workflows/release.yml`](../.github/workflows/release.yml). Each GitHub Release attaches:

- `lightitup-windows-x86_64.exe`: standalone Authenticode-signed `lightitup.exe`
- `lightitup-windows-x86_64.zip`: Authenticode-signed `lightitup.exe`, curated `examples/`, `README.md`, `CHANGELOG.md`, and `lightitup-signing-public.cer` when signed with the workflow's ephemeral certificate
- `SHA256SUMS.txt`: SHA-256 hashes of every release asset

Verify a download in PowerShell:

```powershell
(Get-FileHash .\lightitup-windows-x86_64.zip -Algorithm SHA256).Hash.ToLower()
Select-String lightitup-windows-x86_64.zip .\SHA256SUMS.txt
Get-AuthenticodeSignature .\lightitup.exe | Format-List Status, StatusMessage, SignerCertificate
```
