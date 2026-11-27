# LightItUp

**A native Windows desktop widget engine built in Rust** combining Rainmeter's ultra-light footprint and wallpaper-pinned ergonomics with JSX/TSX and polyglot authoring, universal custom datasources, and an agent-first Co-Design control plane.

> **Status:** Active development. **Milestone 1A, 1B, 2, 3 Core, and Milestone 3B** (live Win32 desktop daemon, single-GPU `Windows.UI.Composition` `HostBackdropBrush` frosted glass, Helper-Window `Win+D` stack, Named Pipe IPC, zero-allocation idle tick fingerprinting, HMR file watcher, `oxc` + QuickJS-NG / polyglot `process` NDJSON / zero-VM `declarative` runtimes, `builtin`/`fs`/`http`/`shm`/`command`/`script`/`data.push` datasources, bidirectional `[[actions]]` (`toggle_markdown_task`, `audio.*`, `media.*`, `http`, `command`, `emit`), WIC `Image` + Direct2D `Svg` paths, `${secret:KEY}` auto-interpolation, `IDesktopWallpaper` context, `.liup` archives, widget groups, native MCP server, and confined Codemode sandbox) are implemented and verified. Release CLI/daemon binary measures **11.39 MB** (`1.67 ms` release JS eval on `examples/atelier-desk`).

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

## Target Performance Budgets (12 Simultaneous Active Widgets)

| Metric | Target Budget | Notes |
|---|---:|---|
| **Total RAM (12 widgets)** | **15 - 35 MB** | Single native daemon process; 0 Chromium processes unless `webview` opt-in used |
| **Idle CPU** | **< 0.1%** | Event-driven dirty invalidation; 0 frames rendered when state & springs are idle |
| **Daemon Cold Start** | **< 50 ms** | Native Rust binary + lazy sensor initialization |
| **Widget Hot-Reload (HMR)** | **< 5 ms** | Fast `oxc` strip/transpile + QuickJS-NG re-eval + dirty-rect repaint |
| **Headless PNG Preview** | **~1 - 5 ms** | Direct2D offscreen render + PNG encode + `tree.json` |
| **Release Binary Size** | **~5 - 10 MB** | Lean Rust dependencies + Windows inbox graphics/COM APIs |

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

# Render the transparent Atelier Desk showcase widget headlessly to PNG + layout tree JSON
cargo run -p lightitup-cli -- widget preview examples/atelier-desk `
  --out target/atelier-desk.png `
  --tree target/atelier-desk.tree.json `
  --json

# Test custom filesystem, WinHTTP, Windows shared memory (`shm`), and structured `command` datasources
cargo run -p lightitup-cli -- source test fs examples/atelier-desk/notes.md --parser markdown-tasks --json
cargo run -p lightitup-cli -- source test shm Local\\MySharedMem --max-bytes 256 --json
cargo run -p lightitup-cli -- source test command --cmd powershell --cmd "-NoProfile" --cmd "-Command" --cmd "Write-Output ok" --json
cargo run -p lightitup-cli -- sensor list --json
cargo run -p lightitup-cli -- sensor read system.cpu --json
```

### Run Live Desktop Widgets

```powershell
# Start the background desktop daemon (single native process + System Tray)
cargo run -p lightitup-cli -- daemon start --json

# Deploy transparent frosted widgets directly onto your Windows desktop
cargo run -p lightitup-cli -- widget upsert examples/atelier-desk --json
cargo run -p lightitup-cli -- widget upsert examples/minimal-clock --json

# Move, trigger bidirectional actions, control widget groups, capture screenshots, or roll back
cargo run -p lightitup-cli -- widget list --json
cargo run -p lightitup-cli -- widget move atelier-desk --anchor top-right --layer desktop --json
cargo run -p lightitup-cli -- widget action atelier-desk toggle_todo --args '{"line":2}' --json
cargo run -p lightitup-cli -- group list --json
cargo run -p lightitup-cli -- group toggle workspace --json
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

---

## Workspace Layout

See [`docs/DESIGN.md`](docs/DESIGN.md) for the full architecture, COM/WinRT threading model, protocol schemas, and design rationale.

| Crate | Responsibility |
|---|---|
| `lightitup-protocol` | `WidgetManifest`, `WidgetNode` scene IR, style structs, JSON-RPC / NDJSON schemas |
| `lightitup-win` | Win32 desktop host (`SHELLDLL_DefView`), `IDesktopWallpaper` context, Helper-Window `Win+D` stack, anchor placement, `WM_NCHITTEST` click-through, visibility groups, fullscreen detection, System Tray |
| `lightitup-render` | Taffy Flexbox/Grid layout, utility class & color parser, analytic springs, Direct2D / DirectWrite / WIC `Image` / Direct2D `Svg` / `Windows.UI.Composition` live presenter + headless PNG |
| `lightitup-sources` | Topic bus (TTL expiry), mock overrides, 10 built-in telemetry topics (`system.*`, `audio.volume`, `media.now_playing`, `os.*`), `fs`, WinHTTP `http` (`${secret:KEY}`), `shm`, `command`, bidirectional `[[actions]]`, DPAPI vault |
| `lightitup-runtime` | `oxc` + QuickJS-NG `js` micro-runtime, confined `script` transformers, polyglot NDJSON `process` runtime, zero-VM `declarative` JSON/TOML runtime |
| `lightitup-daemon` | Single-GPU STA UI + `DWriteTextMeasurer`, Named Pipe IPC, idle-skip HMR, live `Click`/`Wheel` actions, widget groups, snapshots, `.liup` bundles |
| `lightitup-agent` | Agent SDK `.d.ts` / authoring guides, native MCP server (`stdio` + HTTP), confined Codemode |
| `lightitup-cli` | Unified `lightitup` binary (`doctor`, `monitor`, `sensor`, `source`, `data`, `group`, `daemon`, `widget`, `mcp`, `exec`, `secret`, `theme`, `sdk`) |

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
- [x] **Milestone 3B — Interactive Actions, Rich Rendering, Sensors & Groups:** Bidirectional `[[actions]]` (`toggle_markdown_task`, `append_line`, `audio.*`, `media.*`, `http`, `command`, `emit`) + live `onClick`/`onWheel` dispatch, `command` & `script` datasources, `${secret:KEY}` HTTP auto-interpolation, WIC `Image` + Direct2D `Svg` paths, `system.disk` / `system.battery` / `audio.volume` / `media.now_playing` / `os.window` / `os.recycle_bin`, `IDesktopWallpaper` context, `group list|show|hide|toggle|reload`, and `11.39 MB` LTO-stripped release binary
- [ ] **Milestone 3C (Up Next):** `stream` (WebSocket/SSE), live 60fps springs & `_hover`/`_active`, WASAPI loopback `audio.fft`, `system.gpu`, `display.brightness`, wallpaper rect crop, GPU device-loss recovery, pipe DACL + policy engine, `WM_DISPLAYCHANGE`/`WM_MOVING` edge snapping, and lazy opt-in `webview`

---

## License

[MIT](Cargo.toml)
