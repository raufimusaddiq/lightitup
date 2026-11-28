# LightItUp

**A native Windows desktop widget engine built in Rust** for crisp frosted-glass 2D widgets and real-time 3D PBR / WGSL shader widgets on your wallpaper — without Electron or background Chromium bloat.

> **Release `v0.2.0`:** Adds the native **`wgpu` DirectX 12 3D engine** with zero-copy DX12↔D3D11 texture interop, GPU buffer pooling, 60fps 3D animation loop, physical PBR lighting, shadows, IBL reflections, alpha-aware bloom, glTF 2.0 (static, animations, skinning, morph targets), procedural 3D sculpt builders, 3D raycast picking & spherical camera orbit, direct desktop drag & corner resize scaling, right-click widget controls, D2D `textShadow`, WinRT Wi-Fi/Bluetooth toggles, the upgraded **Widget Showcase** console, `lunar-observatory` & `mist-suite` examples, and `proptest` math verification (`197` workspace tests passing, **`20.96 MB`** single-file Windows binary).

<p align="center">
  <img src="examples/atelier-desk/preview.png" alt="Atelier Desk transparent frosted widget rendered natively by LightItUp Direct2D" width="780" />
  <br />
  <sub><code>examples/atelier-desk</code> rendered natively via <code>oxc</code> &rarr; <code>rquickjs</code> &rarr; <code>taffy</code> &rarr; Direct2D / DirectWrite with live Markdown tasks and frosted glass (zero browser engine).</sub>
</p>

---

## How to Use

### 1. Download & Extract

1. Go to [GitHub Releases](https://github.com/raufimusaddiq/lightitup/releases) and download `lightitup-windows-x86_64.zip`.
2. Right-click the `.zip` file → **Extract All...** into any folder you like (for example `C:\Users\<YourName>\LightItUp`).

> **Note:** LightItUp runs on **Windows 10 and Windows 11 (64-bit)**. No Rust installation, Node.js, or developer tools are needed to run the release download.

### 2. Open the Widget Showcase (Recommended)

Open the extracted folder, right-click inside the folder → **Open in Terminal** (or PowerShell), and run:

```powershell
.\lightitup.exe showcase --open
```

This starts LightItUp quietly in your system tray and opens the interactive **Widget Showcase** page in your browser:

- Browse all built-in widgets (`3D & WGSL`, `2D Desktop`, and `Polyglot Process`).
- Click **Deploy Live** on any card to place that widget directly onto your desktop.
- Click **Remove** to take a widget off your desktop, or **Reload** to refresh it.
- Use **Theme Studio** at the top to switch accent colors (or match your Windows wallpaper color) across every live widget at once.

### 3. Move, Resize & Manage Widgets on Your Desktop

- **Move a widget:** Drag any widget directly on your desktop (or hold `Alt` and drag anywhere on it). Widgets gently snap to screen edges and other widgets, and stay pinned cleanly on your desktop layer even when you press `Win+D`.
- **Orbit 3D widgets:** On interactive 3D widgets like *Orbital 3D Gyroscope*, drag the 3D stage to spin the view or click interactive 3D parts.
- **Resize a widget:** Drag any corner of a widget window to scale it up or down — 3D scenes re-render crisply at the new resolution.
- **Right-click menu on any widget:**
  - **Lock Position & Size** — prevent accidental dragging or resizing.
  - **Always on Top** — float a widget above normal windows when needed.
  - **Reset Size (100%)** — return a resized widget back to its default dimensions.
  - **Reload Widget** / **Edit Mode (Move All)** / **Close Widget** / **Exit LightItUp**.
- **System Tray icon:** Right-click the LightItUp icon near your Windows clock anytime to reopen the **Widget Showcase**, toggle **Edit Mode**, **Reload All Widgets**, or **Exit LightItUp**.

### 4. Start Automatically with Windows (Optional)

If you want your desktop widgets to return automatically after signing into Windows:

```powershell
.\lightitup.exe daemon autostart enable
```

To turn auto-start off later, or quit the background app cleanly:

```powershell
.\lightitup.exe daemon autostart disable
.\lightitup.exe daemon stop
```

### 5. Add More Widgets or Share Bundles

- Place a widget folder on your desktop:
  ```powershell
  .\lightitup.exe widget upsert examples\lunar-observatory
  ```
- Export or import a portable single-file `.liup` widget package:
  ```powershell
  .\lightitup.exe widget import .\my-widget.liup
  ```

---

## Included Widgets

See [`docs/SHOWCASE.md`](docs/SHOWCASE.md) for screenshots, live previews, and detailed specs of all 8 bundled widgets:

- **[`examples/lunar-observatory`](examples/lunar-observatory)**: Real-time lunar phase lit by physical sunlight and sculpted with procedural Voronoi craters + `fbm3` maria in a WGSL surface hook over a twinkling star sky.
- **[`examples/orbital-3d`](examples/orbital-3d)**: PBR metallic torus gyro rings, wireframe sphere cage, and emissive octahedron core on DX12 with a live CPU / GPU VRAM HUD.
- **[`examples/shader-aurora`](examples/shader-aurora)**: Full-bleed WGSL fragment aurora reacting to CPU load and live WASAPI loopback audio FFT bands.
- **[`examples/atelier-desk`](examples/atelier-desk)**: Frosted glass desktop console combining clock, per-core CPU histogram, memory/network telemetry, and clickable Markdown tasks from [`notes.md`](examples/atelier-desk/notes.md).
- **[`examples/mist-suite`](examples/mist-suite)**: Frameless desktop suite with 5-day weather forecast, calendar, Recycle Bin counter, quick Wi-Fi / Bluetooth / brightness / volume controls, and mirrored upload/download network graph.
- **[`examples/media-pill`](examples/media-pill)**: Interactive SMTC now-playing media pill with album art, transport controls, volume slider, and 16-band audio FFT bars.
- **[`examples/minimal-clock`](examples/minimal-clock)**: Compact starter clock with CPU/RAM strip that auto-sizes to fit its content.
- **[`examples/python-monitor`](examples/python-monitor)**: Polyglot Python NDJSON GPU + CPU widget with no JavaScript involved.

---

## Highlights & Architecture

- **Single Native Engine (`Direct2D` + `wgpu` DX12):** Renders 2D frosted glass (`HostBackdropBrush` acrylic/blur) and lazy hardware-accelerated 3D scenes (`wgpu` DX12 with zero-copy DX12↔D3D11 shared textures, pooled GPU buffers, 4× MSAA, PCF shadows, IBL reflections, and alpha-aware bloom) inside a single native Windows process.
- **Event-Driven & Responsive:** Sleeps cleanly when idle, wakes on OS sensor updates, clicks/drags, or 60fps 3D/spring animations, and automatically hides/pauses desktop widgets when a fullscreen app or game runs.
- **Universal OS Telemetry & Actions:** Built-in Windows sensors for time, CPU, memory, disk, network, battery, DXGI GPU/VRAM, system audio & WASAPI FFT, DDC/CI display brightness, now-playing media, active window, Recycle Bin, Wi-Fi, and Bluetooth — plus custom `fs`, `http` (`ETag` + DPAPI encrypted secrets), `stream` (WebSocket/SSE), `shm`, and `command` datasources.
- **Multi-Runtime Widget Format:** Author widgets in TSX/JSX (`oxc` + QuickJS-NG sandbox with `useSource`, `useState`, `usePersistedState`, `useAction`, `useTheme`), polyglot NDJSON processes (`process`), or zero-VM TOML/JSON (`declarative`).

---

## Release Summary (`v0.2.0`)

| Metric | Measured (`v0.2.0`) | Notes |
|---|---|---|
| **Release Binary (`lightitup.exe`)** | **20.96 MB** | Single LTO-stripped Windows x64 binary (`21,979,648` bytes; CLI + daemon + Showcase + MCP + Direct2D + `wgpu` DX12 + QuickJS-NG + `oxc`) |
| **Workspace Test Suite** | **197 passed, 0 failed** | Across all 8 workspace crates (`+ 2` opt-in ignored GPU soak/frame-budget benchmarks), including `proptest` math invariants |
| **Release Integrity** | **Signed + `SHA256SUMS.txt`** | Tagged releases attach Authenticode-signed executables, curated `examples/`, and SHA-256 checksums via [`.github/workflows/release.yml`](.github/workflows/release.yml) |

---

## For Developers & AI Agents

### Build & Verify from Source

- **Prerequisites:** Windows 10/11 (`x86_64-pc-windows-msvc`), [Rust](https://rustup.rs/) (Edition 2024), Visual Studio Build Tools / Windows SDK.

```powershell
# Run unit tests, property tests, and live Named Pipe integration tests
cargo test --workspace

# Build optimized single-file release executable
cargo build --release -p lightitup-cli

# Inspect Win32 desktop host, monitors/DPI, and Direct2D/DX12 readiness
cargo run -p lightitup-cli -- doctor --json

# Render a 2D or 3D widget headlessly to PNG (and inspect layout overflow)
cargo run -p lightitup-cli -- widget preview examples/lunar-observatory --out target/lunar.png --json

# Capture a multi-frame filmstrip of a 60fps animated 3D widget
cargo run -p lightitup-cli -- widget preview examples/orbital-3d --frames 4 --dt 0.12 --out target/orbital-strip.png --json
```

### Authoring SDK, MCP & Codemode

```powershell
# Print the full Widget Authoring Guide & TypeScript definitions
lightitup sdk

# Start the native MCP server (stdio or localhost HTTP)
lightitup mcp
lightitup mcp --http 127.0.0.1:7777 --token dev-secret

# Run a confined QuickJS-NG Codemode script (`engine.*` sandbox)
lightitup exec --inline "return engine.desktop.context().monitors.length;" --json
```

### Workspace Crates

See [`docs/DESIGN.md`](docs/DESIGN.md) for architecture details, [`docs/SHOWCASE.md`](docs/SHOWCASE.md) for the widget gallery & 2D/3D API reference, and [`CHANGELOG.md`](CHANGELOG.md) for release notes.

| Crate | Responsibility |
|---|---|
| `lightitup-protocol` | `WidgetManifest`, `WidgetNode`, `Scene3dSpec`, animation/picking types, JSON-RPC / NDJSON schemas |
| `lightitup-win` | Win32 desktop host (`SHELLDLL_DefView`), `IDesktopWallpaper`, Helper-Window `Win+D`, direct drag & corner resize, right-click context menu, `WM_MOVING` snapping, hotkeys, tray, autostart |
| `lightitup-render` | Taffy Flexbox/Grid layout, Direct2D/DirectWrite/WIC/Svg renderer, `WidgetSpringAnimator`, zero-copy DX12↔D3D11 interop, `wgpu` 3D PBR/shadows/IBL/bloom/fog/glTF/WGSL hooks/picking, property tests |
| `lightitup-sources` | Topic bus, 15 built-in OS sensors, shared `source.toml`, `fs`/`http`/`stream`/`shm`/`command` sources, `[[actions]]`, DPAPI secret vault |
| `lightitup-runtime` | `oxc` + warm QuickJS-NG pool (`useState`, `usePersistedState`, `useAction`, `<canvas3d>` recorder/orbit), polyglot `process` NDJSON, `declarative` runtime, lazy `webview` bridge |
| `lightitup-daemon` | Single-GPU STA engine, Named Pipe IPC + SDDL DACL, policy engine, 60fps 3D & spring loop, HMR watcher, group/stage management, HTTP Showcase console, webhook server |
| `lightitup-agent` | Agent SDK guides & `.d.ts`, headless draft & multi-state matrix previews, native MCP server, confined QuickJS Codemode |
| `lightitup-cli` | Unified `lightitup` binary (`showcase`, `widget`, `daemon`, `sdk`, `mcp`, `exec`, `doctor`, `desktop`, `hotkey`, `sensor`, `source`, `data`, `group`, `policy`, `secret`, `theme`, `monitor`) |

---

## License

[MIT](Cargo.toml)
