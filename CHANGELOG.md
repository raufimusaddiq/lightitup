# Changelog

All notable changes to LightItUp are documented in this file.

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
