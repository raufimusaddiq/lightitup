# Changelog

All notable changes to LightItUp are documented in this file.

## [Unreleased]

### Added
- Community files: `LICENSE` (MIT), `CODE_OF_CONDUCT.md`, `CONTRIBUTING.md`, `SECURITY.md`, `ACCESSIBILITY.md`, issue and pull request templates.

## [0.2.1] - 2026-11-28

### Added

- Custom LightItUp app icon embedded in `lightitup.exe` and used for the system tray (DPI-matched), the showcase favicon, and the README.
- `assets/social-preview.png` (1280×640) repository social card.

### Changed

- README header: centered icon above the title (it previously floated misaligned next to the heading on GitHub).

## [0.2.0] - 2026-11-28

Native Windows **`wgpu` DirectX 12 3D Engine**, zero-copy DX12↔D3D11/D2D interop, 60fps animation & glTF 2.0 support, interactive desktop UX, and upgraded Showcase console.

### Highlights

- **Native 3D Engine (`lightitup-render`, `lightitup-protocol`, `lightitup-runtime`):**
  - Linear HDR PBR pipeline on `wgpu` DX12 with 4× MSAA, physical lights (`directional`, `point`, `spot`, `hemisphere`, `ambient`), `toneMapping` (`neutral`, `aces`, `agx`, `reinhard`, `none`), PCF shadow maps (`castShadow` / `receiveShadow`), equirectangular & WGSL `fn sky(dir: vec3f)` IBL environments, alpha-aware HDR bloom, distance/exponential fog, and PBR texture maps (`map`, `normalMap`, `roughnessMap`, `metalnessMap`, `emissiveMap`, `aoMap`) with LRU GPU caching.
  - Procedural 3D mesh builders (`ctx.lathe`, `ctx.loft`, `ctx.tube`, `ctx.extrude`, `ctx.geometry`), GPU instancing (`ctx.instances`), transform groups (`ctx.group`), orthographic & auto-fit cameras, low-poly segment control, shared WGSL math library (`fbm2/3`, `simplex2/3`, `voronoi2/3`, `srgb_to_linear`, `rotate2`), per-mesh `material.wgsl` `fn surface(s: SurfaceIn) -> Surface` hooks, and confined `asset://` resolution with structured diagnostics (`Widget` render warnings, mapped WGSL errors, blank/clipped detection).
  - Full **glTF 2.0 / GLB** loading: static meshes, node TRS keyframe animations (`STEP`, `LINEAR`, `CUBICSPLINE`), linear-blend skeletal skinning, and morph target blending (`animation`, `animationTime`, `animationSpeed`, `animationLoop`, `morphWeights`).
  - **Zero-copy DX12↔D3D11 shared texture interop** with LUID adapter matching, double-buffered per-node render slots, pooled GPU vertex/uniform/shadow/readback buffers, untextured bind-group reuse, and automatic CPU fallback.
  - **60fps 3D animation loop & interaction:** `<canvas3d animate fps={60} orbit onMeshClick onMeshHover>` plus per-mesh `onClick`/`onHover` via CPU raycast picking, built-in spherical orbit drag/wheel camera, zero-JS uniform-only fast path for running shaders/surface hooks/glTF clips, fullscreen-app pause, and CLI `--frames N --dt S` horizontal filmstrip PNG preview.

- **Desktop UX, 2D Polish & Runtime Performance (`lightitup-win`, `lightitup-daemon`, `lightitup-sources`, `lightitup-runtime`):**
  - Direct widget window drag (plus `Alt+Drag` edit mode) and corner-handle resize scaling with native-resolution 3D re-rendering (`scale` passed into renderer without blurry bitmap stretch).
  - Native Windows right-click context menu on widget windows (*Lock Position & Size*, *Always on Top*, *Reset Size (100%)*, *Reload Widget*, *Edit Mode*, *Close Widget*, *Exit LightItUp*).
  - Warm QuickJS-NG widget VM pool for faster re-evaluations, targeted source refresh after brightness/Wi-Fi/Bluetooth/Recycle Bin actions, Direct2D `textShadow`, WinRT Wi-Fi & Bluetooth radio toggle actions (`os.wifi_toggle`, `os.bluetooth_toggle`), CSS shorthand padding string parsing, and inherited `<div>` text typography.

- **Showcase Console, Examples & Verification (`showcase/`, `examples/`, `lightitup-agent`):**
  - Upgraded **Widget Showcase** (`showcase/index.html` + `showcase.rs`): displays all 8 curated examples cleanly without benchmark clutter (`eval-*` excluded from discovery & release zip), responsive preview framing, wallpaper palette swatch in Theme Studio, flicker-free status polling, four verified v0.2.0 playground presets (*3D PBR Orbital Gyro*, *3D Sculpt & Surface*, *WGSL Fragment Shader*, *2D Frosted Glass + Canvas*) surfacing `diagnostics` & `stats3d`.
  - Added [`examples/lunar-observatory`](examples/lunar-observatory) and [`examples/mist-suite`](examples/mist-suite), and upgraded [`examples/orbital-3d`](examples/orbital-3d) and [`examples/shader-aurora`](examples/shader-aurora) to v0.2.0 HDR PBR.
  - Added `proptest` property-based verification across 3D camera/projection math, raycast picking, glTF animation sampling, procedural geometry winding/Euler/bounds, shadow/color helpers, spring convergence, and `asset://` confinement, fixing real `NaN`/`Inf` edge-case bugs in `SpringState::step`, `norm3`/`look_at`, and `keyframe_interval`.

### Verified Release Metrics (`v0.2.0`)

- Workspace tests: **197 passed, 0 failed** across all 8 workspace crates (`+ 2` opt-in ignored GPU soak/frame-budget benchmarks)
- Release binary (`target/release/lightitup.exe`): **20.96 MB** (`21,979,648` bytes)

## [0.1.0] - 2026-11-27

Initial public release of **LightItUp**, a native Windows desktop widget engine built in Rust (`Direct2D` / `DirectWrite` / `Windows.UI.Composition` + `taffy` + `oxc` + QuickJS-NG).

### Highlights

- **Single-GPU Composition Desktop Engine (`lightitup-daemon`, `lightitup-win`):**
  - Desktop-pinned transparent frosted windows (`SHELLDLL_DefView` + Helper-Window `Win+D` stack + `TaskbarCreated` recovery + `WS_EX_NOACTIVATE` / `WS_EX_TOOLWINDOW`).
  - `Windows.UI.Composition` `HostBackdropBrush` acrylic/frosted surfaces with pure-Rust `IGraphicsEffectD2D1Interop` Gaussian blur, `DXGI_ERROR_DEVICE_REMOVED` recovery, `WM_DISPLAYCHANGE` monitor hotplug parking, and `WM_MOVING` magnetic edge snapping.
  - Current-user SDDL Named Pipe DACL (`\\.\pipe\lightitup`), `balanced` / `strict` / `dev` capability policy engine, persistent `state.json`, immutable per-widget revision snapshots + instant `widget rollback`, and `.liup` portable bundle archives.
  - Global Windows hotkeys (`hotkey register|unregister|list` via `RegisterHotKey`/`UnregisterHotKey`) and opt-in localhost-only bearer-authenticated HTTP push webhook (`POST /push/<topic>` via `--webhook` / `--webhook-token`).

- **Multi-Runtime Execution (`lightitup-runtime`):**
  - Default `js` runtime (`oxc` TSX/JSX transpiler + QuickJS-NG sandbox) with hard heap/CPU watchdogs, `useSource`, `useTheme`, `useState`, `usePersistedState`, `useAction`, and inline closure handlers (`onClick`, `onMiddleClick`, `onDoubleClick`, `onHover`, `onWheel`, `onDrag`, `onChange`).
  - Polyglot `process` runtime speaking one-shot and long-lived (`PersistentProcessSession`) NDJSON over stdio with deterministic RAII child reaping (`examples/python-monitor`).
  - Zero-VM `declarative` TOML/JSON template runtime and lazy `webview` session bridge with zero idle Chromium overhead.

- **Direct2D Rendering, Motion & Controls (`lightitup-render`):**
  - Native painting for `Box`, `Text` (`DirectWrite`), `Canvas` 2D primitives (`bars`, `sparkline`, `arc`, `roundRect`, `radialGlow`), WIC `Image` (including `asset://` traversal-safe loading), Direct2D path `Svg`, native interactive `Slider`, and `TextInput`.
  - Event-driven 60fps `WidgetSpringAnimator` interpolating layout bounds (`width`/`height`), opacity, transforms, and RGBA background colors with zero idle CPU usage.
  - Private widget font loading (`AddFontResourceExW` with `FR_PRIVATE`), Gaussian-blurred `--wallpaper` preview compositing (`CLSID_D2D1GaussianBlur`), and 16x16 WCAG 2.1 `WallpaperPalette` contrast extraction.

- **Universal Datasources & Actions (`lightitup-sources`):**
  - 15 built-in Windows topics (`system.{time,cpu,memory,disk,network,battery,gpu}`, `audio.{volume,fft}`, `display.brightness`, `media.now_playing`, `os.{window,recycle_bin,wifi,bluetooth}`).
  - Custom `fs` (`raw`, `json`, `markdown-tasks`, `toml`, `yaml`, `jsonl-tail`, `csv`, `sqlite-query`), WinHTTP `http` (with DPAPI `${secret:KEY}` interpolation and `ETag`/`If-None-Match` `304` caching), `stream` (WebSocket + SSE auto-reconnect), Windows `shm`, structured `argv` `command`, confined `script` transformers, TTL `data.push`, and shared `source.toml` topics.
  - Bidirectional `[[actions]]` including markdown task toggling, media transport, audio volume control, structured commands, HTTP requests, `os.clipboard_set`, `os.launch`, `os.empty_recycle_bin`, and `os.lock`.

- **Agent Co-Design Plane (`lightitup-agent`, `lightitup-cli`):**
  - Headless Direct2D single-shot and multi-state comparison matrix previews (`widget_preview_states` / `previewStates`) with overflow/clipping reports (`tree.json`).
  - `widget stage` / `widget promote` rollout workflow and `desktop context` (`wallpaperPalette` + monitors + desktop host discovery).
  - Native MCP server (`stdio` and loopback HTTP with bearer token + `Origin` checks), dynamic `engine://*` and `widget://*/*` resources, and confined `Proxy`-backed QuickJS-NG Codemode sandbox (`lightitup exec`).

### Verified Release Metrics (`v0.1.0`)

- Workspace tests: **60 unit tests passing across all 7 workspace crates (`0` failed)**
- Release binary (`target/release/lightitup.exe`): **13.36 MB** (`14,008,320` bytes)
- Live 3-widget release daemon (`minimal-clock` + `atelier-desk` + `media-pill`): **70.23 MB** working set, **0.000%** idle CPU, **34.30 ms** live CLI reload
