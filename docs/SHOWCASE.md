# LightItUp Widget Showcase

**Native Windows 2D Direct2D + Lazy 3D `wgpu` DX12 + WGSL Shaders + Zero Browser Overhead**

Every widget below is a real bundle from [`examples/`](../examples). Each preview was rendered headlessly by the same Direct2D + `wgpu` pipeline that draws the widget on your desktop.

[← README](../README.md) · [Changelog](../CHANGELOG.md) · [Gallery](#live-widget-showcase-gallery) · [2D + 3D Reference](#2d--3d-canvas--wgsl-reference) · [Headless Verification](#discover-and-verify-headlessly) · [Launch & Releases](#launch-the-live-interactive-showcase)

---

## Live Widget Showcase Gallery

| Widget | Runtime | Size | Capabilities |
| --- | --- | --- | --- |
| [`orbital-3d`](#orbital-3d--orbital-3d-gyroscope) | `js` | 380 × 220 | 3D wgpu DX12 · 2D Direct2D |
| [`shader-aurora`](#shader-aurora--aurora-wgsl-shader) | `js` | 360 × 148 | WGSL Fragment Shader · WASAPI FFT |
| [`atelier-desk`](#atelier-desk--atelier-desk) | `js` | 780 × 324 | 2D Direct2D · FS Markdown Tasks |
| [`media-pill`](#media-pill--media--audio-pill) | `js` | 360 × 136 | 2D Direct2D · WASAPI FFT |
| [`minimal-clock`](#minimal-clock--minimal-clock) | `js` | 360 × 176 | 2D Direct2D |
| [`python-monitor`](#python-monitor--python-gpu-monitor) | `process` | 280 × 104 | Python NDJSON |

### `orbital-3d` · Orbital 3D Gyroscope

<img src="../examples/orbital-3d/preview.png" alt="Orbital 3D Gyroscope widget: coral metallic torus, ice-blue wireframe torus and white octahedron core beside a clock, GPU name, CPU and VRAM readout" width="380" />

Two metallic torus gyro rings (one wireframe) and an emissive octahedron core, plus an orbiting satellite sphere. They're lit by a directional light and an accent point light on `wgpu` DX12. A DirectWrite HUD shows the clock, GPU adapter, CPU load and VRAM. Drag the stage to orbit.

- **Runtime:** `js` · **Size:** 380 × 220 · **Groups:** `desktop`, `3d`
- **Capabilities:** `3D wgpu DX12`, `2D Direct2D`
- **Sources:** `system.time`, `system.cpu`, `system.gpu`
- **Files:** [`widget.toml`](../examples/orbital-3d/widget.toml) · [`src/widget.tsx`](../examples/orbital-3d/src/widget.tsx)

### `shader-aurora` · Aurora WGSL Shader

<img src="../examples/shader-aurora/preview.png" alt="Aurora WGSL Shader widget: teal-to-coral aurora band behind CPU percentage and time" width="360" />

A full-bleed WGSL fragment shader: a teal-to-coral aurora band animated by `u.resolution_time.z`, warmed by CPU load in `u.params0.x` and rippled by `fft_band(1u)` / `fft_band(5u)` from the WASAPI loopback FFT. A DirectWrite HUD sits on top.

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

Widgets are TSX modules evaluated in a sandboxed QuickJS runtime. Data comes from `useSource(topic)`; state comes from `useState` / `usePersistedState`; theme tokens come from `useTheme()`. Full typings live in [`sdk_widget.d.ts`](../crates/lightitup-agent/src/sdk_widget.d.ts).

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

```tsx
export default function FrostedSpark() {
  const cpu = useSource("system.cpu") || {};
  const series = (cpu.cores || [22, 41, 33, 58, 47, 71]).map((v) => Number(v) / 100);

  return (
    <div style={{ width: 340, height: 150, padding: 16, borderRadius: 18, backdropBlur: "frosted",
                  background: "rgba(36,36,34,0.62)", borderWidth: 1, borderColor: "rgba(255,255,255,0.14)" }}>
      <canvas
        width={308}
        height={84}
        draw={(ctx) => {
          ctx.radialGlow(250, 30, 130, 60, { inner: "rgba(255,90,54,0.30)", outer: "rgba(255,90,54,0)" });
          ctx.line(0, 83, 308, 83, { stroke: "rgba(255,255,255,0.2)", width: 1 });
          ctx.sparkline(0, 6, 308, 74, series, { stroke: "#ff5a36", fill: "rgba(255,90,54,0.16)", width: 2, dot: "#ff5a36" });
        }}
      />
      <span style={{ fontSize: 24, fontWeight: "semibold", color: "#f6f5f1", fontVariant: "tabular-nums" }}>
        {`${Math.round(cpu.usage || 0)}% CPU`}
      </span>
    </div>
  );
}
```

### 3D: `<canvas3d>` / `<scene3d>` (`CanvasContext3D`, `wgpu` DX12)

The 3D path is **lazy**: the DX12 device is only created once a widget actually contains a `<canvas3d>`, `<scene3d>` or `<shader>` node. Rendering uses 4× MSAA, a `depth32float` depth buffer and premultiplied-alpha output composited into the 2D surface.

**Primitives (`Primitive3D`):** `cube`, `box`, `sphere`, `icosphere`, `torus`, `cylinder`, `cone`, `octahedron`, `plane`, `ring`

| Context call | Purpose |
| --- | --- |
| `ctx.clear(color \| null)` | Clear color (`"rgba(0,0,0,0)"` for transparent) |
| `ctx.ambient(color?, intensity?)` | Ambient light |
| `ctx.camera(position, target?, { fovDeg?, near?, far?, up? })` | Perspective camera |
| `ctx.light(position, { color?, intensity?, kind?: "directional" \| "point" })` | Add a light |
| `ctx.mesh(primitive, opts)` / `ctx.torus(opts)` / `ctx.sphere(opts)` / … | Add a mesh |
| `ctx.shader(wgsl, { time?, uniforms?, audioBands? })` | Fullscreen WGSL pass |

**Mesh options (`Mesh3dSpec`):** `position`, `rotationDeg` (or `rotation`), `scale` (number or `[x, y, z]`), `color`, `emissive`, `metallic`, `roughness`, `opacity`, `wireframe`, `segments`.

```tsx
export default function OrbitalGyro() {
  const time = useSource("system.time") || {};
  const accent = useTheme().accent || "#ff5a36";
  const spin = Number(time.second || 0) * 6;

  return (
    <canvas3d
      width={186}
      height={186}
      draw={(ctx) => {
        ctx.clear("rgba(0,0,0,0)");
        ctx.ambient("#89b4fa", 0.42);
        ctx.camera([0, 1.35, 3.65], [0, 0, 0], { fovDeg: 40 });
        ctx.light([4.5, 5.5, 4.0], { color: "#ffffff", intensity: 1.35, kind: "directional" });
        ctx.light([-3.5, -2.0, 2.5], { color: accent, intensity: 1.6, kind: "point" });

        ctx.torus({ color: accent, rotationDeg: [60, spin, 14], scale: 1.08, metallic: 0.85, roughness: 0.22, segments: 40 });
        ctx.torus({ color: "#7aa2f7", rotationDeg: [-45, -spin * 0.7, 52], scale: 0.84, wireframe: true, segments: 28 });
        ctx.octahedron({ color: "#f6f5f1", emissive: accent, scale: 0.36, metallic: 0.45, roughness: 0.2 });
      }}
    />
  );
}
```

`<scene3d>` is the declarative form of the same `Scene3dSpec`. It takes props in place of a `draw` callback:

```tsx
<scene3d
  width={160}
  height={160}
  clearColor="rgba(0,0,0,0)"
  ambientColor="#89b4fa"
  ambientIntensity={0.4}
  camera={{ position: [0, 1.4, 3.6], target: [0, 0, 0], fovDeg: 40 }}
  lights={[{ position: [4, 5, 4], color: "#ffffff", intensity: 1.3, kind: "directional" }]}
  meshes={[
    { primitive: "icosphere", color: "#7aa2f7", wireframe: true, scale: 0.9 },
    { primitive: "cone", color: "#ff5a36", metallic: 0.7, roughness: 0.3, scale: 0.4 },
  ]}
/>
```

### WGSL: `<shader>`

`wgsl` may be **a fragment body only**. LightItUp wraps it in `fn fs_main(in: VsOut) -> @location(0) vec4<f32>` behind a fullscreen-triangle vertex shader. It may also be a full module that defines its own `fn fs_main` (and optionally `fn vs_main`).

| Binding | Value |
| --- | --- |
| `u.resolution_time` | `vec4(width, height, time, aspect)` |
| `u.params0` | `uniforms[0..3]` |
| `u.params1` | `uniforms[4..7]` |
| `u.fft` | `array<vec4<f32>, 4>`: 16 audio bands |
| `fft_band(i: u32)` | `audioBands[i]`, clamped to `0..15` |
| `in.uv`, `in.ndc` | Fullscreen varyings (`uv` 0..1, top-left origin) |

```tsx
const AURORA_WGSL = `
let uv = in.uv;
let t = u.resolution_time.z;
let cpu_norm = clamp(u.params0.x / 100.0, 0.08, 1.0);
let wave = sin(uv.x * 6.2831 + t * 0.9 + fft_band(1u) * 3.0) * 0.16;
let band = smoothstep(0.42, 0.0, abs(uv.y - 0.56 - wave));
let glow = mix(vec3<f32>(0.18, 0.84, 0.72), vec3<f32>(1.0, 0.35, 0.21), cpu_norm);
return vec4<f32>(vec3<f32>(0.06, 0.07, 0.11) + glow * band, 0.92);
`;

export default function Aurora() {
  const time = useSource("system.time") || {};
  const cpu = useSource("system.cpu") || {};
  const fft = useSource("audio.fft") || {};

  return (
    <shader
      width={360}
      height={148}
      time={Number(time.second || 0)}
      uniforms={[Math.round(cpu.usage || 0)]}
      audioBands={fft.bands || []}
      wgsl={AURORA_WGSL}
      style={{ borderRadius: 16 }}
    />
  );
}
```

---

## Discover and Verify Headlessly

Humans and agents use the same three surfaces to find out what the machine can render. They can then rasterise a draft to PNG without putting a window on the desktop.

| Surface | Discover capabilities | Render a draft headlessly |
| --- | --- | --- |
| **MCP** (`lightitup mcp`) | `render_capabilities` returns `canvas2d` methods, `canvas3d` primitives, tags and `wgslUniforms` | `widget_preview_draft` with `{ dir?, code?, width?, height?, mocks?, theme?, outPath? }` returns a PNG and layout report |
| **Codemode** (sandboxed JS) | `engine.render.capabilities()` and `engine.desktop.context().gpu3d` (`available`, `adapterName`, `backend`, `features`, `primitives`) | `engine.widgets.previewDraft({ code, width, height })` |
| **Showcase HTTP** (`127.0.0.1`) | `GET /api/overview` returns `gpu3d`, `sensorsCount`, `daemonStatus`, `examples` | `POST /api/preview/draft` with `{ code, width, height }` |

A draft render reports `jsEvalMs`, `renderMs`, `jsMemoryBytes`, `clippedNodes`, `zeroSizedNodes`, `warnings`, `consoleLogs` and `pngBase64`. A widget is ready to ship when it renders with **0 clipped nodes** and **0 zero-sized nodes**.

```js
// Codemode
const caps = engine.render.capabilities();
const gpu = engine.desktop.context().gpu3d;   // e.g. { available: true, adapterName: "NVIDIA GeForce RTX 4060", backend: "Dx12", ... }
const draft = engine.widgets.previewDraft({ dir: "examples/orbital-3d" });
```

---

## Launch the Live Interactive Showcase

```powershell
lightitup showcase --open      # starts the daemon if needed and opens http://127.0.0.1:7780/
lightitup showcase --json      # prints { "showcaseUrl": ..., "opened": ... }
```

You can also right-click the tray icon and choose **Open Widget Showcase**.

The [live console](../showcase/index.html) includes:

- A live engine strip showing PID, working set, active widgets, the `gpu3d` adapter and backend, the 15 OS sensors, and CPU, GPU/VRAM, time, media/volume and Wi-Fi/BT telemetry
- **Theme Studio** accents (Coral `#ff5a36`, Glacier `#7aa2f7`, Emerald `#7ee787`, Ultraviolet `#c084fc`, Amber `#f59e0b`), pushed to every live widget through `POST /api/theme`
- A gallery with **Deploy Live** / **Stage Hidden** / **Promote** / **Reload** / **Remove** per example, plus a toggle between `preview.png` and a live desktop capture (`/api/widgets/<id>/live.png`)
- A TSX playground with `<canvas3d>`, `<shader>` and `<canvas>` presets that renders through `POST /api/preview/draft`

The server binds loopback only and rejects `POST` requests from non-loopback `Origin`s. If you open `showcase/index.html` straight from disk, it falls back to a static gallery built from `examples/*/preview.png`.

## Signed Releases

Tagged builds come from [`.github/workflows/release.yml`](../.github/workflows/release.yml). Each GitHub Release attaches:

- `lightitup-windows-x86_64.zip`: an Authenticode-signed `lightitup.exe`, plus `examples/`, `README.md`, `CHANGELOG.md` and, when present, `lightitup-signing-public.cer`
- `SHA256SUMS.txt`: SHA-256 hashes of every release asset

Verify a download in PowerShell:

```powershell
# 1. Hash matches the published SHA256SUMS.txt
(Get-FileHash .\lightitup-windows-x86_64.zip -Algorithm SHA256).Hash.ToLower()
Select-String lightitup-windows-x86_64.zip .\SHA256SUMS.txt

# 2. Authenticode signature on the extracted binary (SHA-256 digest, RFC 3161 timestamp)
Get-AuthenticodeSignature .\lightitup.exe | Format-List Status, StatusMessage, SignerCertificate

# 3. Optional: compare the signer thumbprint to the bundled public certificate
$cer = New-Object System.Security.Cryptography.X509Certificates.X509Certificate2 .\lightitup-signing-public.cer
(Get-AuthenticodeSignature .\lightitup.exe).SignerCertificate.Thumbprint -eq $cer.Thumbprint
```

> If the build was signed with the workflow's ephemeral self-signed certificate rather than a CA-issued one, `Get-AuthenticodeSignature` reports `UnknownError` / "not trusted". That is expected. In that case the signature only proves the binary is unchanged since signing. Your integrity anchor is the `SHA256SUMS.txt` downloaded from the GitHub Release page, because the `.cer` ships inside the same zip it vouches for.
