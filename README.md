<h1 align="center">
  <img src="assets/icon.svg" alt="LightItUp app icon" width="96" height="96" /><br />
  LightItUp
</h1>

**A native Windows desktop widget engine built in Rust** for crisp frosted-glass 2D widgets and real-time 3D PBR / WGSL shader widgets on your wallpaper — with zero Electron or Chromium overhead. 🖥️

> **🎉 Release `v0.2.2`** adds **Bend 2 formal verification** (`450` universally quantified Lean-kernel-verified laws across `11` domains in `specs/`), Bend-first CI & release gating, security hardening (loopback `Origin`/URL authority, WebView2 XSS & session confinement, `asset://` confinement, atomic bundle import cap), and `381` passing workspace & conformance tests. **`v0.2.1`** added the app/tray icon; **`v0.2.0`** introduced the native **`wgpu` DirectX 12 3D engine** with zero-copy DX12↔D3D11 interop, PBR/shadows/IBL/bloom, glTF 2.0, procedural 3D sculpting, raycast picking, and the upgraded **Widget Showcase**.

<p align="center">
  <img src="examples/lunar-observatory/preview.png" alt="Lunar Observatory 3D Moon widget rendered natively by LightItUp Direct2D and wgpu DX12" width="480" />
  <br />
  <sub>🌙 <code>examples/lunar-observatory</code> — physically lit 3D cratered moon &amp; WGSL starfield sky rendered natively on Direct2D + <code>wgpu</code> DX12 (zero browser engine).</sub>
</p>

---

## 🚀 How to Install & Connect Your AI Agent

No Rust, Node.js, or developer tools needed — LightItUp ships as a single portable Windows app.

### 1. 📥 Download & Unzip

1. Open [GitHub Releases](https://github.com/raufimusaddiq/lightitup/releases) and download **`lightitup-windows-x86_64.zip`**.
2. Right-click the `.zip` file → **Extract All...** into a folder such as **`C:\LightItUp`**.

> Runs on **Windows 10 and Windows 11 (64-bit)**. Your widgets folder will also include ready-made `examples\` you can deploy right away.

### 2. 🤖 Connect to Your AI Agent (MCP)

Add LightItUp to your AI app's MCP settings (works with **Claude Desktop**, **Cursor**, **Windsurf**, **VS Code**, **Antigravity**, **Claude Code**, **Codex**, or any MCP-compatible client):

```json
{
  "mcpServers": {
    "lightitup": {
      "command": "C:\\LightItUp\\lightitup.exe",
      "args": ["mcp"]
    }
  }
}
```

- **Claude Desktop:** Open *Settings → Developer → Edit Config* and paste under `mcpServers`, then restart Claude Desktop.
- **Cursor / Windsurf / VS Code:** Open *MCP Settings* and add the server entry above (update `C:\\LightItUp\\` if you extracted somewhere else).

> 💡 **Tip:** LightItUp includes a built-in **Agent SDK Guide** and headless visual previewer, so your AI agent automatically knows how to design 2D/3D widgets, check screenshots for clipping or layout issues, and adjust colors to match your Windows wallpaper.

### 3. 💬 Ask Your Agent to Build or Manage Widgets

Once the MCP config above is saved, your AI agent can immediately inspect your screen, design custom 2D/3D widgets, and visually verify screenshots for you using plain English:

- *"Create a minimal frosted clock and weather widget in the top-right corner matching my wallpaper colors."*
- *"Build a 3D widget using `examples/lunar-observatory` or design a glowing 3D orb that reacts to CPU load."*
- *"Move my media widget to the bottom-left and make the accent color ice blue."*
- *"Start LightItUp on my desktop if it isn't running yet, then deploy my new widget."* *(Agents with tool/terminal access can launch the desktop tray host automatically; otherwise launch `.\lightitup.exe showcase --open` once from the folder to start the tray icon and open the visual Showcase.)*

> 🌐 **Visual Gallery & One-Click Themes:** Whenever LightItUp is running in your Windows system tray, right-click the tray icon and choose **Open Widget Showcase** to browse all 8 built-in widgets, click **Deploy Live** / **Remove**, or switch accent themes with one click.

### 4. 🖱️ Desktop Controls (Mouse Only)

- **Move any widget:** Drag it directly on your desktop (or hold `Alt` and drag). Widgets snap cleanly to screen edges and other widgets, and stay pinned to your wallpaper even when you press `Win+D`.
- **Orbit 3D widgets:** Drag the 3D stage on interactive 3D widgets (like *Orbital 3D Gyroscope*) to spin the camera.
- **Resize cleanly:** Drag any corner handle of a widget — 3D scenes re-render crisply at the scaled resolution.
- **Right-click any widget:** *Lock Position & Size*, *Always on Top*, *Reset Size (100%)*, *Reload Widget*, *Edit Mode (Move All)*, *Close Widget*, or *Exit LightItUp*.
- **System Tray icon:** Right-click the LightItUp icon near your clock to open the **Widget Showcase**, toggle **Edit Mode**, **Reload All Widgets**, or exit.

---

## 🎨 Included Widgets

See [`docs/SHOWCASE.md`](docs/SHOWCASE.md) for previews and full technical specs of all 8 bundled widgets:

- 🌙 **[`examples/lunar-observatory`](examples/lunar-observatory)**: Real-time lunar phase lit by physical sunlight and sculpted with Voronoi craters + `fbm3` maria in a WGSL surface hook over a star sky.
- 🪐 **[`examples/orbital-3d`](examples/orbital-3d)**: PBR metallic torus gyro rings, wireframe sphere cage, and emissive octahedron core on DX12 with a CPU / GPU VRAM HUD.
- 🌌 **[`examples/shader-aurora`](examples/shader-aurora)**: Full-bleed WGSL fragment aurora reacting to CPU load and live WASAPI loopback audio FFT bands.
- 📊 **[`examples/atelier-desk`](examples/atelier-desk)**: Frosted glass desktop console combining clock, per-core CPU histogram, memory/network sparklines, and clickable Markdown tasks from [`notes.md`](examples/atelier-desk/notes.md).
- 🌦️ **[`examples/mist-suite`](examples/mist-suite)**: Frameless desktop suite with 5-day weather forecast, calendar, Recycle Bin counter, quick Wi-Fi / Bluetooth / brightness / volume controls, and network graph.
- 🎵 **[`examples/media-pill`](examples/media-pill)**: Interactive SMTC now-playing media pill with album art, transport controls, volume slider, and 16-band audio FFT bars.
- 🕒 **[`examples/minimal-clock`](examples/minimal-clock)**: Compact starter clock with CPU/RAM bar strip that auto-sizes to its content.
- 🐍 **[`examples/python-monitor`](examples/python-monitor)**: Polyglot Python NDJSON GPU + CPU widget with no JavaScript involved.

---

## ⚡ Highlights

- **Single Native Engine (`Direct2D` + `wgpu` DX12):** Renders frosted acrylic 2D glass (`HostBackdropBrush`) and lazy hardware-accelerated 3D scenes (zero-copy DX12↔D3D11 shared textures, pooled GPU buffers, 4× MSAA, PCF shadows, IBL reflections, alpha-aware bloom, and glTF 2.0) in one lightweight Windows process.
- **Zero-Idle Wakeup & Game-Aware:** Sleeps cleanly when idle, wakes on OS telemetry changes or 60fps 3D/spring animations, and automatically pauses widgets when fullscreen apps or games run.
- **15 Built-in OS Sensors & Actions:** Time, CPU, memory, disk, network, battery, GPU/VRAM, volume & WASAPI audio FFT, monitor brightness, media now-playing, active window, Recycle Bin, Wi-Fi, and Bluetooth — plus custom `fs`, `http` (`ETag` + DPAPI encrypted secrets), `stream` (WebSocket/SSE), `shm`, and `command` datasources.
- **Multi-Runtime Widgets:** Author widgets in TSX/JSX (`oxc` + QuickJS-NG sandbox), polyglot NDJSON processes (Python, PowerShell, Go, etc.), or zero-VM TOML/JSON declarative templates.

---

## 📦 Release Summary (`v0.2.0`)

| Metric | Measured (`v0.2.0`) | Notes |
|---|---|---|
| **Release Binary (`lightitup.exe`)** | **20.96 MB** | Single LTO-stripped Windows x64 binary (`21,979,648` bytes; CLI + daemon + Showcase + MCP + Direct2D + `wgpu` DX12 + QuickJS-NG + `oxc`) |
| **Workspace Test Suite** | **197 passed, 0 failed** | Across all 8 workspace crates (`+ 2` opt-in ignored GPU soak/frame-budget benchmarks), including `proptest` math invariants |
| **Release Integrity** | **Signed + `SHA256SUMS.txt`** | Tagged releases attach Authenticode-signed executables, curated `examples/`, and SHA-256 checksums via [`.github/workflows/release.yml`](.github/workflows/release.yml) |

---

## 🛠️ For Developers & Power Users

### Build from Source

- **Prerequisites:** Windows 10/11 (`x86_64-pc-windows-msvc`), [Rust](https://rustup.rs/) (Edition 2024), Visual Studio Build Tools / Windows SDK.

```powershell
# Run unit tests, property tests, and live Named Pipe integration tests
cargo test --workspace

# Build optimized single-file release executable
cargo build --release -p lightitup-cli
```

### CLI Quick Reference

```powershell
lightitup showcase --open                                  # Start daemon (if needed) & open Web Showcase
lightitup daemon autostart enable                          # Start automatically with Windows sign-in
lightitup widget upsert examples\lunar-observatory         # Deploy a widget bundle onto the desktop
lightitup widget preview examples\orbital-3d --frames 4 --dt 0.12 --out strip.png
lightitup mcp --http 127.0.0.1:7777 --token dev-secret     # Streamable HTTP MCP server
lightitup sdk                                              # Print Widget Authoring Guide & .d.ts types
lightitup exec --inline "return engine.desktop.context().monitors.length;"
lightitup doctor                                           # Check desktop host, monitors & DX12 readiness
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

## 📣 Brand & Publicity Assets

- App & System Tray Icon: [`assets/icon.svg`](assets/icon.svg) · [`assets/icon-512.png`](assets/icon-512.png) · [`assets/lightitup.ico`](assets/lightitup.ico)
- GitHub Social Preview & Release Card (`1280×640`): [`assets/social-preview.png`](assets/social-preview.png) *(ready to upload under GitHub Repository **Settings → General → Social preview**)*

---

## 📄 License

[MIT](LICENSE)
