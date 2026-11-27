# LightItUp

**A native Windows desktop widget engine built in Rust** combining Rainmeter's ultra-light footprint and wallpaper-pinned ergonomics with JSX/TSX and polyglot authoring, universal custom datasources, and an agent-first Co-Design control plane.

> **Release `v0.1.0`:** First public release delivering **Milestones 1–3 + v0.1.0 parity** — live Win32 desktop daemon, single-GPU `Windows.UI.Composition` `HostBackdropBrush` frosted glass, Helper-Window `Win+D` stack, hardened current-user Named Pipe DACL + `balanced`/`strict`/`dev` policy engine, zero-CPU idle ticks & 60fps spring/`_hover`/`_active` animator (width/height/RGBA color + layout), GPU device-loss recovery, `WM_DISPLAYCHANGE` monitor parking & `WM_MOVING` magnetic edge snapping, HMR file watcher, `oxc` + QuickJS-NG stateful JS hooks (`useState`, `usePersistedState`, `useAction`) / persistent polyglot NDJSON `process` / zero-VM `declarative` / lazy `webview` bridge runtimes, native `<slider>` & `<input>` controls, all **15** built-in OS sensors (including `os.wifi`, `os.bluetooth`, WASAPI loopback `audio.fft`, DXGI `system.gpu`, DDC/CI `display.brightness`), shared datasources + `toml`/`yaml`/`jsonl-tail`/`csv`/`sqlite-query` + `ETag` `304` HTTP caching, localhost-only `--webhook` push server, global Win32 hotkeys (`hotkey register|list|unregister`), WCAG wallpaper palette context (`desktop context`), staged rollout (`widget stage|promote`), widget groups, `HKCU` auto-start, native MCP server (`engine://*` + `widget://*/*` resources + multi-state previews), and confined Codemode (`60` workspace tests passing, **`13.36 MB`** release binary, **`0%`** idle CPU, **`34.30 ms`** live reload across **3 simultaneous desktop widgets**).

<p align="center">
  <img src="examples/atelier-desk/preview.png" alt="Atelier Desk transparent frosted widget rendered natively by LightItUp Direct2D" width="780" />
  <br />
  <sub><code>examples/atelier-desk</code> rendered natively via <code>oxc</code> &rarr; <code>rquickjs</code> &rarr; <code>taffy</code> &rarr; Direct2D / DirectWrite with live <code>fs</code> markdown-tasks and transparent frosted glass (zero browser engine).</sub>
</p>

---

## Core Principles

- **Native, Light, and Fast by Default:** A single Rust daemon renders widgets directly with **Direct2D / DirectWrite / `Windows.UI.Composition`** (`HostBackdropBrush` + pure-Rust `IGraphicsEffectD2D1Interop` Gaussian blur) and **Taffy** Flexbox/Grid. No Chromium or WebView2 process unless a widget explicitly opts into the lazy escape hatch.
- **Zero Lock-In Across Every Layer:** Write widgets in **JSX/TSX** (default, via `oxc` + embedded QuickJS-NG), or bring planned **polyglot NDJSON processes** (Python, PowerShell, Go, Rust) and **zero-VM declarative TOML/JSON**. Style with utility classes, inline style objects, SVG, Canvas 2D primitives, and analytic springs.
- **Minimal Universal Core:** Zero hardcoded app-specific integrations (no bundled RTSS, HWiNFO, Obsidian, or Docker adapters). Instead, LightItUp exposes universal OS primitives (`builtin`, `http`, `stream`, `fs`, `shm`, `script`, `command`, `push`) so humans and AI agents compose any integration on demand without bloating the daemon.
- **Agent-First Closed Loop:** Headless PNG capture, layout/overflow `tree.json` inspection, `--mock` sensor overrides, structured `--json` CLI output, instant revision rollback, and upcoming MCP / confined Codemode surfaces let agents verify visuals instead of coding blind.

---

## Measured Release Footprint (Windows x64, 3 Simultaneous Widgets)

| Metric | Target Budget | Measured (`target/release/lightitup.exe`) | Notes |
|---|---:|---:|---|
| **Release Binary Size** | **~5 - 15 MB** | **13.36 MB** | Single LTO-stripped binary (`14,008,320` bytes; CLI + daemon + MCP + D2D + QuickJS + `oxc`) |
| **Live Daemon Working Set** | **15 - 35 MB (CPU-only) / GPU host** | **70.23 MB** | Includes D3D11 / Direct2D / DirectWrite / `Windows.UI.Composition` driver heaps for `minimal-clock` + `atelier-desk` + `media-pill` |
| **Idle CPU** | **< 0.1%** | **0.000%** | Event-driven `Notify` animation wakeup + fingerprint skip when idle |
| **JS Widget Re-Eval** | **< 5 ms** | **1.32 - 2.84 ms** | `rquickjs` eval on `media-pill` / `atelier-desk` (`~151 - 176 KB` JS heap) |
| **Live Pipe HMR Reload** | **< 50 ms** | **34.30 ms** | Full CLI -> Named Pipe -> JSX eval -> Taffy -> Composition round-trip (`atelier-desk`) |
| **Headless PNG Preview** | **~1 - 5 ms JS** | **1.32 ms JS** | `media-pill` (`360x136`) with 0 clipped nodes (`--wallpaper` composites live Gaussian-blurred backdrop) |

---

## Quick Start

### Prerequisites

- **OS:** Windows 10 or Windows 11 (`x86_64-pc-windows-msvc`)
- **Toolchain:** [Rust](https://rustup.rs/) (Edition 2024) + Visual Studio Build Tools / Windows SDK

### Run Tests & Headless Preview

```powershell
# Run workspace unit and live Named Pipe daemon integration tests
cargo test --workspace

# Check Win32 desktop host (SHELLDLL_DefView), monitors/DPI, and Direct2D GPU readiness
cargo run -p lightitup-cli -- doctor --json

# Render Atelier Desk headlessly over your cropped real desktop wallpaper
cargo run -p lightitup-cli -- widget preview examples/atelier-desk `
  --wallpaper `
  --out target/atelier-desk.png `
  --tree target/atelier-desk.tree.json `
  --json

# Test custom `fs`, `http`, `shm`, `stream` (WebSocket/SSE), and structured `command` sources
cargo run -p lightitup-cli -- source test fs examples/atelier-desk/notes.md --parser markdown-tasks --json
cargo run -p lightitup-cli -- source test shm Local\\MySharedMem --max-bytes 256 --json
cargo run -p lightitup-cli -- source test stream ws://127.0.0.1:9001/ws --protocol ws --json
cargo run -p lightitup-cli -- source test command --cmd powershell --cmd "-NoProfile" --cmd "-Command" --cmd "Write-Output ok" --json
cargo run -p lightitup-cli -- sensor list --json
cargo run -p lightitup-cli -- sensor read system.gpu --json
cargo run -p lightitup-cli -- sensor read audio.fft --json
```

### Run Live Desktop Widgets

```powershell
# Start the background desktop daemon (single native process + System Tray)
cargo run -p lightitup-cli -- daemon start --json

# Deploy transparent frosted widgets directly onto your Windows desktop
cargo run -p lightitup-cli -- widget upsert examples/atelier-desk --json
cargo run -p lightitup-cli -- widget upsert examples/minimal-clock --json
cargo run -p lightitup-cli -- widget upsert examples/media-pill --json
cargo run -p lightitup-cli -- widget stage examples/python-monitor --json
cargo run -p lightitup-cli -- widget promote python-monitor --json

# Register global hotkeys, query WCAG wallpaper palette, control groups, or toggle auto-start
cargo run -p lightitup-cli -- desktop context --json
cargo run -p lightitup-cli -- hotkey register "Ctrl+Alt+G" "group.toggle:desktop" --json
cargo run -p lightitup-cli -- hotkey list --json
cargo run -p lightitup-cli -- group list --json
cargo run -p lightitup-cli -- group toggle workspace --json
cargo run -p lightitup-cli -- policy get --json
cargo run -p lightitup-cli -- policy set balanced --json
cargo run -p lightitup-cli -- daemon autostart status --json
cargo run -p lightitup-cli -- widget inspect atelier-desk --screenshot target/live.png --json
cargo run -p lightitup-cli -- daemon edit-mode --enabled true --json
cargo run -p lightitup-cli -- widget rollback atelier-desk --json
cargo run -p lightitup-cli -- daemon stop --json
```

### Agent Co-Design (MCP, Codemode & DPAPI Vault)

```powershell
# Start native MCP server over stdio (or localhost-only Streamable HTTP)
cargo run -p lightitup-cli -- mcp
cargo run -p lightitup-cli -- mcp --http 127.0.0.1:7777 --token dev-secret

# Run a confined QuickJS-NG Codemode script (`engine.*` Proxy sandbox)
cargo run -p lightitup-cli -- exec --inline "return engine.desktop.context().monitors.length;" --json

# Push TTL-scoped events, export/import `.liup` bundles, or update shared theme tokens
cargo run -p lightitup-cli -- data push push.build --data '{"state":"passing"}' --ttl-ms 30000 --json
cargo run -p lightitup-cli -- widget export examples/atelier-desk --out target/atelier-desk.liup --json
cargo run -p lightitup-cli -- widget import target/atelier-desk.liup --out-dir target/imported-atelier --json
cargo run -p lightitup-cli -- secret set OLLAMA_TOKEN "local-token"
cargo run -p lightitup-cli -- theme set accent "#FF5A36" --json
```

---

## Example Widgets

- **[`examples/atelier-desk`](examples/atelier-desk)**: Transparent frosted glass desktop instrument combining `system.time`, `system.cpu`, `system.memory`, `system.network`, live `fs` (`markdown-tasks`) from [`notes.md`](examples/atelier-desk/notes.md), a Direct2D Bezier load curve, and a 20-core histogram.
- **[`examples/minimal-clock`](examples/minimal-clock)**: Compact starter clock + CPU/RAM telemetry widget ([`widget.toml`](examples/minimal-clock/widget.toml), [`src/widget.tsx`](examples/minimal-clock/src/widget.tsx)).
- **[`examples/media-pill`](examples/media-pill)**: Interactive frosted media & audio controller using `media.now_playing`, `audio.volume`, 16-band WASAPI `audio.fft`, play/next actions, wheel/drag volume `<slider>`, and custom SVG fallback ([`widget.toml`](examples/media-pill/widget.toml), [`src/widget.tsx`](examples/media-pill/src/widget.tsx), [`preview.png`](examples/media-pill/preview.png)).
- **[`examples/python-monitor`](examples/python-monitor)**: Tier 2 polyglot Python NDJSON GPU + CPU widget reading `system.cpu` and `system.gpu` over stdio ([`widget.toml`](examples/python-monitor/widget.toml), [`widget.py`](examples/python-monitor/widget.py)).

---

## Workspace Layout

See [`docs/DESIGN.md`](docs/DESIGN.md) for the full architecture, COM/WinRT threading model, protocol schemas, and design rationale, and [`CHANGELOG.md`](CHANGELOG.md) for the `v0.1.0` release notes.

| Crate | Responsibility |
|---|---|
| `lightitup-protocol` | `WidgetManifest`, `WidgetNode` scene IR, style structs, JSON-RPC / NDJSON / `WallpaperPalette` schemas |
| `lightitup-win` | Win32 desktop host (`SHELLDLL_DefView`), `IDesktopWallpaper`, Helper-Window `Win+D` stack, live `WM_MOVING` edge snapping, monitor disconnect/hotplug helpers, drag/char input, global `RegisterHotKey`/`UnregisterHotKey`, `HKCU` auto-start, System Tray |
| `lightitup-render` | Taffy Flexbox/Grid layout + `_hover`/`_active`, `WidgetSpringAnimator` (position/scale/width/height/RGBA background), CSS `transform`, Direct2D/DirectWrite + private widget fonts (`AddFontResourceExW`) + WIC `Image` + D2D `Svg` + native `Slider`/`TextInput` + `CLSID_D2D1GaussianBlur` wallpaper previews + WCAG `extract_wallpaper_palette` + `DXGI` device-loss recovery |
| `lightitup-sources` | Topic bus (TTL expiry), 15 built-in telemetry topics (WASAPI `audio.fft`, DXGI `system.gpu`, DDC/CI `display.brightness`, SMTC thumbnail, `os.wifi`, `os.bluetooth`), shared `source.toml` specs, `fs` (`markdown-tasks`/`toml`/`yaml`/`jsonl-tail`/`csv`/`sqlite-query`), WinHTTP `http` (`ETag`/`304`) & `stream` (WS/SSE), `shm`, `command`, `[[actions]]` (incl. `os.clipboard_set`/`os.launch`/`os.empty_recycle_bin`/`os.lock`), DPAPI vault |
| `lightitup-runtime` | `oxc` + QuickJS-NG stateful `js` (`useState`, `usePersistedState`, `useAction`, inline closure callbacks), confined `script` transformers, persistent & one-shot polyglot NDJSON `process`, zero-VM `declarative`, zero-idle-RAM lazy `webview` session bridge |
| `lightitup-daemon` | Single-GPU STA UI + GPU recovery, current-user DACL Named Pipe, `balanced`/`strict`/`dev` policy engine, zero-CPU idle ticks + 60fps `Notify` springs, `WM_DISPLAYCHANGE` parking, `widget.stage`/`widget.promote`, global hotkeys, localhost `--webhook`, streams, groups, `.liup` archives |
| `lightitup-agent` | Agent SDK `.d.ts` / guides, multi-state `StateMatrixRequest` + wallpaper palette desktop context, native MCP server (`engine://*` + `widget://*/*` resources + multi-image state matrix), confined Codemode |
| `lightitup-cli` | Unified `lightitup` binary (`doctor`, `desktop`, `hotkey`, `monitor`, `sensor`, `source`, `data`, `group`, `policy`, `daemon`, `widget`, `mcp`, `exec`, `secret`, `theme`, `sdk`) |

---

## Roadmap & Status

### Milestone 1A — Native Vertical Slice
- [x] Cargo workspace (`edition = "2024"`, `x86_64-pc-windows-msvc`) and protocol crate
- [x] Win32 desktop host (`SHELLDLL_DefView`) & monitor/DPI diagnostics (`doctor`, `monitor list`)
- [x] `oxc` JSX/TS transpiler + `rquickjs` QuickJS-NG micro-runtime (`<div>`, `<span>`, `<canvas>`, `useSource`)
- [x] Taffy Flexbox/Grid + Direct2D/DirectWrite headless PNG + `tree.json` overflow inspection
- [x] Built-in OS telemetry (`system.time`, `system.cpu`, `system.memory`, `system.network`) + `--mock` overrides
- [x] Unified CLI (`lightitup`) + [`examples/minimal-clock`](examples/minimal-clock)

### Milestone 1B — Live Desktop Daemon & Composition
- [x] Live Win32 desktop-pinned windows (`SHELLDLL_DefView` + Helper-Window `Win+D` + `TaskbarCreated` recovery)
- [x] `Windows.UI.Composition` `HostBackdropBrush` frosted glass + pure-Rust `IGraphicsEffectD2D1Interop` Gaussian blur + rounded geometry clip
- [x] Node-accurate `WM_NCHITTEST` click-through, `Alt+Drag`, anchor placement, `pause_on_fullscreen`, System Tray
- [x] Named Pipe IPC (`\\.\pipe\lightitup`), HMR file watcher with last-known-good preservation, `http` (WinHTTP) & `fs` datasources, `widget upsert|list|move|reload|rollback|inspect|remove`
- [x] [`examples/atelier-desk`](examples/atelier-desk) transparent frosted glass showcase widget

### Milestone 2 — Agent Co-Design Plane
- [x] `lightitup mcp` (`stdio` + hardened `127.0.0.1` Streamable HTTP) with `desktop_context`, `source_test`, `widget_preview_draft` (multimodal PNG + `tree.json`), `widget_upsert|list|move|rollback|remove|inspect`, `sensor_mock`, `theme_set`, and `execute_code`
- [x] Confined Codemode (`execute_code` / `lightitup exec`) with lazy `Proxy` namespaces, Levenshtein typo suggestions, and hard heap/CPU watchdogs
- [x] Windows DPAPI secret vault (`${secret:...}` via `CryptProtectData`/`CryptUnprotectData`) and shared persistent `useTheme()` workspace store

### Milestone 3 — Polyglot Runtimes, Leak Hardening & Full Windows Parity
- [x] External `process` NDJSON runtime (Python, PowerShell, Bun/Node, cmd, native executables with RAII child reap) & zero-VM `declarative` TOML/JSON runtime
- [x] Generic Windows `shm` shared-memory datasource (`OpenFileMappingW` + `VirtualQuery` with RAII handle/view guards), TTL `data.push` topics, and `.liup` bundle export/import
- [x] Single-GPU daemon (`DWriteTextMeasurer` + cached `ID2D1Bitmap1` + WinRT `.Close()` + zero-alloc idle ticks + QuickJS GC + watcher unwatch + automated memory-leak soak tests)
- [x] **Milestone 3B — Interactive Actions, Rich Rendering, Sensors & Groups:** Bidirectional `[[actions]]` (`toggle_markdown_task`, `append_line`, `audio.*`, `media.*`, `http`, `command`, `emit`) + live `onClick`/`onWheel` dispatch, `command` & `script` datasources, `${secret:KEY}` HTTP auto-interpolation, WIC `Image` + Direct2D `Svg` paths, `system.disk` / `system.battery` / `audio.volume` / `media.now_playing` / `os.window` / `os.recycle_bin`, `IDesktopWallpaper` context, `group list|show|hide|toggle|reload`
- [x] **v0.1.0 Release Polish (`1–4` Parity):** Stateful JS hooks (`useState`, `usePersistedState`, `useAction`, inline closure `cb:` callbacks), native `Slider` + `TextInput` controls with drag/`WM_CHAR` dispatch, `PersistentProcessSession` streaming NDJSON workers, `WidgetFontRegistration` (`FR_PRIVATE`) & safe `asset://` resolution, 16x16 WCAG `WallpaperPalette` + `CLSID_D2D1GaussianBlur` wallpaper previews, `os.wifi` & `os.bluetooth` sensors (15 built-in topics) + `os.{clipboard_set,launch,empty_recycle_bin,lock}` actions, `fs` parsers (`toml`, `yaml`, `jsonl-tail`, `csv`, `sqlite-query`) & HTTP `ETag`/`304`, shared `source.toml` topics, global Win32 hotkeys, localhost-only `--webhook`, `widget stage`/`promote`, multi-state MCP previews (`widget_preview_states`) & `engine://*`/`widget://*/*` resources, plus [`examples/media-pill`](examples/media-pill) and [`examples/python-monitor`](examples/python-monitor) (`60` workspace tests passing, `13.36 MB` binary, `70.23 MB` live working set on 3 simultaneous widgets, `0%` idle CPU, `34.30 ms` CLI reload)

---

## License

[MIT](Cargo.toml)
