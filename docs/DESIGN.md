# LightItUp — Architecture & Protocol Specification

> **Objective:** A **fully custom Windows-native desktop widget engine** that combines Rainmeter's ultra-light native footprint and wallpaper-pinned ergonomics with modern **JS/DOM-like & polyglot widget authoring**, **fully custom datasources & actions**, and an **agent-first Co-Design control plane** (CLI, MCP, and Codemode).

---

## 1. Vision & Hard Performance Budgets

LightItUp is built around four non-negotiable principles:

1. **Zero Lock-In Across Every Layer:** No fixed widget templates, no mandatory styling syntax or theme tokens, no closed datasource catalog, and no single-language mandate. Humans and AI agents choose *everything*—visual design, layout syntax, runtime language, custom datasources, custom actions, and agent workflow.
2. **Minimal Universal Core:** The daemon ships **no hardcoded app-specific integrations** (such as RTSS, MSI Afterburner, HWiNFO, Obsidian, or Docker). Instead, it exposes lean, universal OS primitives (`fs`, `http`, `stream`, `shm`, `command`, `push`) so agents synthesize any integration on demand without bloating the engine.
3. **Native, Light, and Fast by Default:** A single native Windows daemon renders all widgets via **Direct2D / DirectWrite / `Windows.UI.Composition`** + **Taffy Flexbox/Grid**. Browser engines (Chromium/WebView2) are never loaded unless a widget explicitly opts into the lazy escape hatch.
4. **Agent-Native Closed Loop:** Every surface supports offscreen PNG capture, layout/overflow tree inspection, mock datasource injection, live staging, and instant revision rollback so agents verify visuals instead of coding blind.

### Target Budgets (12 Simultaneous Active Widgets)

Benchmarked against a live 11-widget Rainmeter `Sonder` suite (~116 MB working set / ~155 MB private memory):

| Metric | Target Budget | Notes |
|---|---:|---|
| **Total RAM (12 widgets)** | **15 – 35 MB** | Single native daemon process; 0 Chromium processes unless `webview` opt-in used |
| **Idle CPU** | **< 0.1%** | Event-driven dirty invalidation; 0 frames rendered when state & springs are idle |
| **Daemon Cold Start** | **< 50 ms** | Native Blood binary + lazy sensor initialization |
| **Widget Hot-Reload (HMR)** | **< 5 ms** | Pure-Blood TSX transpile + Psychoscript re-eval + dirty-rect repaint |
| **Headless PNG Preview** | **~1 – 15 ms** | Pure-Blood headless 2D/3D software renderer + PNG encode + `tree.json` |
| **Workspace** | **8 Blood packages + Psychoscript** | `packages/lightitup-*` + `vendor/psychoscript/` + C11 `Ffi.windows` backend shims |

---

## 2. High-Level Architecture & Process Topology

```mermaid
flowchart TB
    subgraph Surfaces["Agent and Human Control Surfaces"]
        CLI["CLI: lightitup ... --json"]
        MCP["MCP Server: stdio and Loopback HTTP"]
        CM["Codemode Sandbox: Psychoscript engine.* via ps.Host.resolve"]
        TRAY["Native Tray and Edit Overlay"]
    end

    IPC["Owner-Only Named Pipe / AF_UNIX 0600 JSON-RPC"]

    subgraph Daemon["lightitup.daemon (Single Native Blood Process)"]
        CTRL["Control Plane: Lifecycle, HMR, Snapshots, Permissions"]
        BUS["Deduplicated Topic Bus and Shared Theme Store"]

        subgraph Sources["lightitup.sources (8 Custom Datasource Kinds + Actions)"]
            S_BUILTIN["builtin: 15 OS Sensors (CPU, GPU, RAM, Net, Audio FFT, Media)"]
            S_CUSTOM["http, stream, fs, shm, script, command, push + SecretVault"]
        end

        subgraph Runtimes["lightitup.runtime (Pluggable Widget Adapters)"]
            R_JS["Tier 1 Default: Psychoscript + Pure-Blood TSX Transpiler"]
            R_PROC["Tier 2 Polyglot: External Process over NDJSON stdio"]
            R_DECL["Tier 3 Zero-VM: Declarative TOML/JSON"]
            R_WEB["Tier 4 Opt-In: Lazy WebView2 Bridge"]
        end

        subgraph Render["lightitup.render + lightitup.win"]
            IR["WidgetNode Scene IR + Analytic Spring Engine + Layout"]
            SW["Pure-Blood Headless 2D/3D Software Rasterizer + PNG Encoder"]
            WIN["C11 Ffi.windows Shims: SHELLDLL_DefView + Win+D + Direct2D/DXGI"]
        end

        WD["Watchdog: Heap Cap, Timeout Interrupt, Crash Backoff, Fullscreen Pause"]
    end

    CLI --> IPC
    MCP --> IPC
    CM --> IPC
    TRAY --> CTRL
    IPC --> CTRL
    CTRL --> BUS
    CTRL --> Runtimes
    CTRL --> SW
    Sources --> BUS
    BUS --> Runtimes
    R_JS --> IR
    R_PROC --> IR
    R_DECL --> IR
    IR --> SW
    IR --> WIN
    WD -.-> Runtimes
    WD -.-> Sources
```

### Binaries & Processes
- **`lightitup.daemon`**: Single background process owning desktop state, deduplicated datasources, mtime HMR polling, 20-deep revision snapshots, policy lattice, Showcase router, and owner-only IPC server (Windows Named Pipe / POSIX `AF_UNIX` `chmod 0600`).
- **`lightitup` (`lightitup.cli.main`)**: Unified multi-call Blood binary covering all 17 commands:
  - `lightitup widget ...` / `source ...` / `daemon ...` / `doctor` — scriptable `--json` CLI.
  - `lightitup mcp` — native JSON-RPC 2.0 MCP server (`stdio` or loopback HTTP with Origin + Bearer gates).
  - `lightitup exec <script>` — standalone confined Psychoscript Code Mode runner (`engine.*` resolved via `ps.Host.resolve`).

### Threading & Windows COM/WinRT Apartment Model
Windows COM/WinRT enforces strict apartment affinity (`RPC_E_WRONG_THREAD` if violated), so daemon threads have crisp ownership boundaries:
- **Win32 UI Thread (Single STA + WinRT `DispatcherQueueController`):** Owns all `HWND`s, `Windows.UI.Composition::Compositor`, live Direct2D surface painting, `taffy` layout, analytic springs, tray icon, and `SetWinEventHook`. Never blocks on network, disk, or JS; woken via cross-thread channel + `PostMessageW(WM_APP_WAKE)`.
- **Tokio Async Pool (MTA):** Owns the Named Pipe IPC server, MCP HTTP server, all custom datasources (`http`, `stream`, `fs`, `shm`, `command`, `push`), HMR file watcher, and telemetry timers.
- **Isolated QuickJS Worker Thread(s):** Runs `rquickjs` widget renders and confined Codemode scripts off the UI thread so heavy script logic or watchdogs never stutter desktop dragging or 120fps animations.
- **Headless D2D Multithread Context:** Offscreen preview rendering acquires `ID2D1Multithread` lock on the shared `ID2D1Device`, allowing headless `preview_draft` PNG generation even with zero live desktop windows open.

---

## 3. Native Windows Desktop Surface Engine (`lightitup-win`)

Built directly on `windows-rs` (`x86_64-pc-windows-msvc`, Windows 10/11, targeting Windows SDK `10.0.26100.0`) with full Win32 `WndProc` ownership rather than generic windowing wrappers.

### Desktop Z-Order Layers (Rainmeter Parity + Win10 / Win11 23H2 / 24H2+ Safe)
- **`desktop` (`AlwaysOnTop = -2`)** *(isolated in `lightitup-win::desktop_layer`)*:
  - Created with `WS_POPUP` + `WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP`.
  - **Dynamic `SHELLDLL_DefView` Discovery:** Dynamically locates `SHELLDLL_DefView` at runtime (under `GetShellWindow()`/`Progman` first, else `explorer.exe`'s top-level `WorkerW`) and takes its live parent via `GetAncestor(def_view, GA_PARENT)`. Re-discovers automatically on `TaskbarCreated` (Explorer restarts), handling Win10, Win11 23H2, and Win11 24H2+ without brittle OS-build checks or `WorkerW` reparenting.
  - **Helper-Window `Win+D` (Show Desktop) Protocol:** Maintains one invisible `Anchor` HWND at `HWND_BOTTOM` and one `Helper` Z-order reference HWND, hooking `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` (plus a light fallback check). When `Win+D` raises the desktop icons host above `Anchor`, `Helper` moves directly behind the backmost `WS_EX_TOPMOST` window (right above the raised desktop icons) and all `desktop`-layer widgets re-stack behind `Helper` (`SWP_NOACTIVATE | SWP_NOOWNERZORDER`); when open windows restore, `Helper` and all `desktop`-layer widgets drop cleanly back to `HWND_BOTTOM`.
- **`normal` (`0`)**: Standard window Z-order.
- **`topmost` (`1`)**: `HWND_TOPMOST` HUD overlay.
- **`stay_topmost` (`2`)**: Re-asserts `HWND_TOPMOST` on Z-order changes for always-visible controls.

### Ergonomics, Layout Anchors & Input
- **Node-Accurate Click-Through (`WM_NCHITTEST`)**:
  - `never`: Entire widget surface receives pointer/wheel events.
  - `always`: Entire surface returns `HTTRANSPARENT` (mouse passes through to desktop/apps).
  - `transparent` *(default)*: Only nodes with visual fill opacity above threshold or interactive handlers (`onClick`, `onWheel`, `onHover`, `onDrag`) intercept input; transparent gaps pass straight through to desktop icons.
- **Edit Mode & `Alt+Drag`**: Holding `Alt` (configurable) or toggling global **Edit Mode** overrides click-through, renders subtle alignment guides, allows dragging/snapping any widget, and syncs the updated position back to persistent layout state so agents see human adjustments.
- **`DynamicWindowSize`**: Resizes the host `HWND` and `Windows.UI.Composition` surface (`CompositionVirtualDrawingSurface`) smoothly when `taffy` root layout bounds change (e.g., hover-expanding weather or volume pills).
- **Rainmeter-Grade Anchor Positioning**:
  - Each widget specifies `monitor` (`"primary"`, `"all"`, index, or stable EDID/device ID), `anchor` (`top-left`, `top`, `top-right`, `left`, `center`, `right`, `bottom-left`, `bottom`, `bottom-right`), `self_anchor` (`0%..100%` per axis), and `offset` (pixels or `%`, supporting edge-relative semantics like Rainmeter's `240R` / `177B`).
  - `snap_edges = true` (magnetic screen/widget edge snapping) and `keep_on_screen = true`.
- **Mixed-DPI & Arbitrary-Shape Live Backdrops**: `DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2` with `WM_DPICHANGED` rescale; `WS_EX_NOREDIRECTIONBITMAP` + `DWMWA_USE_HOSTBACKDROPBRUSH = 1` + `ICompositorDesktopInterop::CreateDesktopWindowTarget`, supporting both standard Acrylic/Mica and arbitrary-shape live `HostBackdropBrush` via `CompositionGeometricClip` / `CompositionMaskBrush`.
- **System Tray & Native Menus**: `Shell_NotifyIconW` tray icon, per-widget custom right-click `HMENU` context menus, global hotkeys (`RegisterHotKey`), and per-widget fullscreen auto-pause (`SHQueryUserNotificationState` + `pause_on_fullscreen = true | false`, default `true`) so decorative wallpaper widgets sleep during games while borderless gaming HUDs (`layer = "topmost"`, `click_through = "always"`, `pause_on_fullscreen = false`) stay live.
- **Monitor Hotplug Parking & Daemon Lifecycle**: Handles `WM_DISPLAYCHANGE` cleanly — widgets anchored to a disconnected monitor park hidden in memory and auto-restore to their exact coordinates on reconnect. Single-instance enforcement uses `Local\LightItUpDaemonMutex`, optional Windows startup registration, graceful shutdown flushing `state.json`, and `--data-dir` portable mode for isolated dev/testing.
- **Wallpaper Context (`desktop.context`, opt-in)**: Reads current wallpaper path/rect via `IDesktopWallpaper`, crops the exact region behind a target widget rectangle, and extracts dominant colors & WCAG contrast luminance so agents design readable typography against the real desktop background.

---

## 4. Ultra-Light Native GPU Renderer & Layout Core (`lightitup-render`)

### `Windows.UI.Composition` + Shared Direct2D Pipeline
- **Single Shared Device & Compositor**: One `ID3D11Device` + `ID2D1Device` + `Windows.UI.Composition::Compositor` (`ICompositorInterop::CreateGraphicsDevice` -> `CompositionGraphicsDevice` + `CompositionVirtualDrawingSurface` sparse dirty-rect tiled surfaces) is shared across **all** widget windows. Adding a widget allocates only lightweight retained layout/scene state and sparse surface tiles — never a separate GPU device or browser process. Idle widgets consume 0 GPU draw cycles.
- **GPU Device-Loss Recovery**: Handles `D2DERR_RECREATE_TARGET` and `DXGI_ERROR_DEVICE_REMOVED` (e.g., driver updates, sleep/resume, RDP reconnects) by transparently rebuilding D3D11/D2D1/`Compositor` resources and re-rendering all active surfaces without losing widget state.
- **Arbitrary-Shape Live Frosted Glass**: Any node requesting backdrop blur/frosted glass places a `SpriteVisual` with `Compositor::CreateHostBackdropBrush()` piped through a pure-Rust `#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]` effect graph (~120 lines wrapping `CLSID_D2D1GaussianBlur` + tint/saturation for `CreateEffectFactory`, zero Win2D C++ dependency), clipped by `CompositionGeometricClip` (`CompositionPathGeometry` from any Direct2D/SVG geometry — circles, pills, hexagons, holes) or `CompositionMaskBrush` (anti-aliased Direct2D alpha mask) on Windows 10 (18362+) and Windows 11.
- **Drawing Primitives (Direct2D 1.1 + DirectWrite + WIC)**:
  - Shapes: Rounded rects (per-corner radii), ellipses, multi-stop linear & radial gradients, per-side borders, clip masks, transforms (`scale`, `rotate`, `translate`).
  - Vector & Canvas 2D: Native Direct2D geometry & SVG 2 paths (`ID2D1SvgDocument` / path parser) + immediate Canvas 2D draw list (`arc`, `bezier`, `line`, `rect`, `path`, `bars`, `gradient`) for gauges, sparklines, and audio FFT visualizers.
  - Effects: Built-in GPU `CLSID_D2D1GaussianBlur`, `CLSID_D2D1Shadow`, opacity groups, and optional custom HLSL pixel shader slots.
  - Typography: DirectWrite (`IDWriteFactory`) supporting all installed Windows fonts, bundled `.ttf`/`.otf` files via custom font collection, variable weights, tabular numerals, line clamping, ellipsis trimming, and color emoji.

### Retained Layout (`taffy`) & Analytic Springs
- **`taffy` Flexbox & Grid**: Computes exact layout boxes from `WidgetNode` styles. Every computed node retains its resolved `(x, y, width, height)` and `overflow` flags for `tree.json` inspection.
- **Analytic Spring & Transition Engine (~250 lines Rust)**:
  - Driven directly on the native tick loop without re-entering JS or Python VMs.
  - Supports critically/under-damped spring interpolation (`stiffness`, `damping`, `duration`, `bounce`) on `x`, `y`, `width`, `height`, `opacity`, `scale`, `rotate`, and colors, plus `enter`/`exit` transitions and `Live` fast-path bindings (e.g., 60–120fps FFT bars or volume drag sliders).

### `WidgetNode` Scene IR
All widget runtimes target one unopinionated JSON/Rust scene tree:

```rust
pub enum NodeKind {
    Box,       // Flex / Grid container, background, border, shadow, blur, clip
    Text,      // DirectWrite text run(s), truncation, tabular nums, gradient fill
    Svg,       // SVG path / inline SVG document
    Image,     // WIC decoded bitmap or dynamic album-art / wallpaper asset
    Canvas,    // Retained vector DrawOp list (arcs, paths, bars, sparklines)
    Slider,    // Native interactive track/thumb with live drag/wheel feedback
    TextInput, // Click-to-focus text field (releases focus on Esc/blur; stays WS_EX_NOACTIVATE otherwise)
}

pub struct WidgetNode {
    pub key: Option<String>,
    pub kind: NodeKind,
    pub style: StyleProps,         // Flexbox/Grid, sizes, colors, gradients, shadows, radius, transform
    pub motion: Option<MotionSpec>,// Spring physics & enter/exit transitions
    pub handlers: EventBindings,   // click, middle_click, double_click, hover, wheel, drag, menu
    pub live: Option<LiveBinding>, // Zero-recommit GPU track / data binding
    pub content: NodeContent,      // Text, SVG string, Image ref, Canvas DrawOps, or Children
}
```

### Styling Frontends (Zero Syntax Lock-In)
All authoring styles compile into the exact same native `StyleProps` (`taffy` layout + Direct2D paint), leaving the choice of ergonomics to the human and agent:

1. **Inline CSS-Like Style Objects (`style={{ ... }}`):** Standard Flexbox/Grid properties, per-corner radii, gradients, `textShadow`, `_hover` / `_active` state overrides, and native spring `transition` specs.
2. **Optional Built-In Utility Class Parser (`className="..."`):** Lightweight Tailwind-like tokens (e.g., `flex flex-col gap-2 p-4 rounded-2xl bg-black/60 border border-white/15 hover:bg-white/10`) parsed natively in Rust with zero Node/Tailwind CLI build step.
3. **Raw JSON `StyleProps` & Opt-In Suite Tokens:** Direct JSON style objects from `process` or `declarative` widgets, plus completely optional workspace theme tokens (`$accent`, `useTheme()`).

| Supported Natively (Direct2D + DirectWrite + Taffy) | Requires Phase 3 Opt-In `runtime = "webview"` |
|---|---|
| Flexbox & CSS Grid, absolute/pinned children, `DynamicWindowSize` | Full CSS cascade & complex selectors (`:nth-child`, `:has()`) |
| RGBA / OKLCH colors, multi-stop linear & radial gradients, gradient text | 3D CSS perspective transforms (`rotateX` / `rotateY`) |
| Per-corner radii, per-side borders, outer & inset Gaussian shadows | Arbitrary HTML forms, `<video>`, `<iframe>` embeds |
| Arbitrary-shape live DWM frosted glass (`HostBackdropBrush` + `CompositionGeometricClip` / `CompositionMaskBrush`), Acrylic/Mica, Gaussian blur, opacity, 2D transforms (`scale`, `rotate`, `translate`) | Heavy third-party DOM/WebGL libraries (Three.js, Leaflet) |
| Any Windows font + bundled `.ttf`/`.otf`, color emoji, tabular numerals, line-clamp ellipsis | |
| Arbitrary SVG 2 paths, Canvas 2D vector drawing, optional HLSL pixel shaders | |
| `_hover` / `_active` states + analytic GPU springs & enter/exit transitions | |

### Headless Offscreen Previewer
The exact same `taffy` + Direct2D pipeline renders offscreen into an `ID2D1Bitmap1` (no `HWND` required, synchronized via `ID2D1Multithread`) in **~1–5 ms**:
- Outputs crisp PNG bytes (transparent, or composited over the user's cropped wallpaper region using `D2D1GaussianBlur` for frosted regions since no live `HWND` exists offscreen).
- Outputs `tree.json`: every node's key, bounds, computed font size, clipped/overflow warnings (`textTruncated`, `outsideBounds`, `zeroSized`), and contrast warnings.
- Accepts synthetic input sequences (`hover`, `click`, `wheel`, `drag`) to render and validate interactive states headlessly.

---

## 5. Polyglot Widget Runtimes (`lightitup-runtime`)

All runtimes share a single `WidgetRuntime` trait (`init`, `push_data`, `dispatch_event`, `tick`, `shutdown`, `metrics`) that outputs `WidgetNode` trees / patches.

| Tier | Runtime (`widget.toml`) | Engine | Footprint / Startup | Best For |
|---|---|---|---|---|
| **1 (Default)** | `js` | Embedded **`rquickjs`** (QuickJS-NG) + `oxc` TS/JSX strip | **~1–2 MB/widget**, <0.5 ms | 90% of widgets: clocks, HUDs, sliders, interactive dashboards, custom JSX/DOM UI |
| **2 (Polyglot)** | `process` | **Any executable/script** (Python, PowerShell, Bun, Node, Go, Rust, C#, Lua) over NDJSON/MsgPack stdio | Host overhead **~0 MB** (+ child proc) | ML/AI monitors, complex local tooling, users/agents writing in their favorite language |
| **3 (Zero-VM)** | `declarative` | Pure-Rust expression & template evaluator | **~0 KB VM overhead** | Ultra-minimal static meters, huge multi-widget packs |
| **4 (Opt-In, Phase 3)** | `webview` | Single lazy shared WebView2 DirectComposition host | **0 MB unless used** | Legacy HTML5/WebGL/iframe/npm visualizations that explicitly need a browser |

### Tier 1: Ergonomic JSX/DOM-Like Micro-Runtime on Native Direct2D
Instead of forcing agents to learn a niche DSL, LightItUp embeds a ~200-line reactive micro-runtime (`@lightitup/ui`) inside QuickJS-NG and strips TypeScript/JSX at load time via `oxc` (no `node_modules` or bundler required, preserving original TSX line numbers in error traces):
- Supports familiar **JSX & CSS Flexbox/Grid objects** (`<div>`, `<span>`, `<svg>`, `<canvas>`, `<input>`, `style={{ display: "flex", gap: 8, padding: 12, borderRadius: 14, background: "rgba(18,20,28,0.75)" }}`).
- Supports standard closures & reactive hooks: `useState`, `usePersistedState(key, default)` *(survives HMR & reboots via `state.json`)*, `useEffect`, `useSource("system.cpu")`, `useTheme()`, `useAction("volume")`, `onClick={() => ...}`, `onWheel={(e) => ...}`, `onHover={(inside) => ...}`.
- Compiles in memory to `WidgetNode` diffs — **DOM/React ergonomics for authors and LLMs, pure Direct2D speed for Windows**.
- **Confinement & Scoped Assets**: Zero ambient FS/network/process globals inside the QuickJS context; hard `set_memory_limit` (default 16 MB/widget) and `set_interrupt_handler` (max slice ms). Local images/fonts resolve strictly via `asset://...` scoped to the widget's `assets/` folder (rejecting `..` traversal) plus inline `data:` URIs.

### Tier 2: Polyglot Process Protocol (NDJSON over stdio)
Any language can either emit `WidgetNode` UI directly (rendered natively in Direct2D!) or act as a headless backend worker feeding a `js` view:

```jsonc
// Host -> Widget Process (stdin)
{"type": "init", "widgetId": "docker-hud", "config": {"compact": false}, "bounds": {"w": 320, "h": 180}}
{"type": "source", "topic": "system.time", "data": {"iso": "2026-11-27T17:00:00+07:00"}}
{"type": "event", "name": "click", "target": "restart-btn", "payload": {"id": "web-1"}}

// Widget Process -> Host (stdout)
{"type": "render", "tree": {"kind": "Box", "style": {"display": "flex", "gap": 8}, "children": [...]}}
// OR patch / backend-worker mode:
{"type": "state.patch", "patch": {"containers": [{"name": "api", "up": true}]}}
// OR invoke host action:
{"type": "action.call", "action": "restart_container", "args": {"id": "web-1"}}
```

---

## 6. Universal Custom Datasources, Actions & Secret Vault (`lightitup-sources`)

Datasources are **first-class, composable, and subscriber-driven**:
- Declare inline inside `widget.toml` (`[[sources]]`) OR share across widgets (`sources/<id>/source.toml`).
- **Automatic Deduplication & Zero Idle Cost**: Multiple widgets subscribing to the same topic share one collector; when 0 widgets subscribe, the collector sleeps/stops.
- **Canonical Topic Envelope**:
  ```json
  {
    "topic": "custom.ollama",
    "status": "ok",
    "updated_at_ms": 1795773600000,
    "latency_ms": 4,
    "data": { "models": ["qwen3:32b"] },
    "error": null
  }
  ```

### The 8 Datasource Kinds

| Kind | Mechanism | Key Capabilities |
|---|---|---|
| **`builtin`** | Native Windows Rust collectors | Universal OS telemetry only: `system.time`, `system.cpu`, `system.memory`, `system.gpu` (DXGI/PDH/NVML), `system.disk`, `system.network`, `system.battery`, `audio.volume`, `audio.fft` (WASAPI loopback), `media.now_playing` (Windows SMTC + album art), `display.brightness`, `os.window`, `os.recycle_bin`, `os.wifi`, `os.bluetooth` |
| **`http`** | Host-managed HTTP poller | CORS-free, ETag/`If-None-Match` (`304`) caching, exponential backoff, JSONPath/regex extract, `${secret:NAME}` header/query injection |
| **`stream`** | Persistent WebSocket / SSE | Single shared connection per URL, auto-reconnect with jitter, heartbeat, message parser (`json`, `ndjson`, `raw`) |
| **`fs`** | `ReadDirectoryChangesW` watcher | **0% polling CPU**; built-in parsers: `json`, `toml`, `yaml`, `jsonl-tail`, `markdown-tasks` (e.g., checklists), `sqlite-query` (read-only), `raw` |
| **`shm`** | Generic Win32 Shared Memory reader | `OpenFileMappingW` / `MapViewOfFile` read-only named memory mapping returning raw `Uint8Array` / `DataView` bytes to JS/`script` parsers; zero app-specific daemon code yet reads *any* telemetry app (RTSS, MSI Afterburner, HWiNFO, GPU-Z, AIDA64, sim-racing) at microsecond latency with zero child-process RAM |
| **`script`** | Confined `rquickjs` transformer | Subscribes to 1+ source topics (`fs`, `shm`, `http`, `builtin`), parses/transforms/aggregates into a derived topic without polling |
| **`command`** / **`process`** | Any local binary/script | Interval execution (`stdout` parsed as `json`, `ndjson`, `lines`, `raw`) OR persistent streaming daemon (`NDJSON` lines); handles anything external including writing back to third-party tools |
| **`push`** | Passive ingest topic | Updated via `lightitup data push <topic>`, MCP tool, Codemode, or authenticated localhost HTTP webhook (`127.0.0.1` bearer token) with optional TTL & disk persistence |

### Bidirectional Custom Actions
Widgets declare named, typed `[[actions]]` wired to UI events (`onClick`, `onWheel`, `onDrag`, context menu):
- **`builtin`**: `audio.set_volume`, `audio.toggle_mute`, `media.play_pause`/`next`/`prev`, `display.set_brightness`, `os.launch` (allowlisted app/URL), `os.clipboard_set`, `os.lock`/`sleep`/`restart`, `os.empty_recycle_bin`.
- **`http`**: Parameterized `POST`/`PUT`/`DELETE` with `${secret:NAME}` (e.g., Home Assistant, webhooks).
- **`fs`**: Scoped structured mutations (e.g., toggle Markdown task `- [ ]` <-> `- [x]` on line `N` inside an allowlisted path).
- **`command`**: Parameterized `argv` template (`["docker", "restart", "{{id}}"]`) with typed argument validation — **never** raw shell string interpolation (`cmd /c` / `sh -c`).
- **`process`**: Forward typed JSON event to a streaming worker's `stdin`.
- **`emit`**: Broadcast event on the daemon bus to trigger widget groups or connected agent listeners.

### Windows Secret Vault (`lightitup-sources::vault`)
- Backed by **Windows Credential Manager (`CredWriteW` / `CredReadW`) / DPAPI** (`CryptProtectData`).
- Agents and `widget.toml` reference `${secret:GITHUB_TOKEN}` — **agents can list secret names (`lightitup secret list`) and request user input via a native masked prompt, never read raw secret values**.
- Resolved in daemon memory only at request execution time, strictly scoped to declared allowlisted hosts/sources.

---

## 7. Widget Bundle Format, Shared Suite Tokens & Groups

Every widget lives in a clean, Git-friendly directory under `%LOCALAPPDATA%\LightItUp\widgets\<id>` (or workspace `./widgets/<id>` during dev):

```text
widgets/
  dev-command-center/
    widget.toml        # Manifest: window, sources, actions, permissions, config_schema
    src/
      widget.tsx       # Entry (JS/TSX, or main.py / layout.json)
    assets/            # Local .ttf/.otf fonts, SVGs, PNG icons
    state.json         # Engine-managed persisted position, monitor ID, user config
```

### Example `widget.toml`

```toml
id = "dev-command-center"
name = "Dev Command Center"
version = "0.1.0"
runtime = "js"
entry = "src/widget.tsx"
groups = ["workspace", "dev-hud"]

[window]
width = 340
height = 200
dynamic_size = true
monitor = "primary"
anchor = "top-right"
self_anchor = ["100%", "0%"]
offset = [-24, 24]
layer = "desktop"                # "desktop" | "normal" | "topmost" | "stay_topmost"
click_through = "transparent"    # "never" | "always" | "transparent"
backdrop = "acrylic"             # "none" | "acrylic" | "mica"
snap_edges = true
keep_on_screen = true
pause_on_fullscreen = true       # set false for borderless gaming HUDs

[[sources]]
id = "todos"
kind = "fs"
path = "C:/Users/KOMPUTER/Notes/Daily/today.md"
parser = "markdown-tasks"

[[sources]]
id = "ollama"
kind = "http"
url = "http://127.0.0.1:11434/api/ps"
interval_ms = 3000

[[sources]]
id = "github"
kind = "http"
url = "https://api.github.com/notifications"
headers = { Authorization = "Bearer ${secret:GITHUB_TOKEN}" }
interval_ms = 60000

[[actions]]
id = "toggle_todo"
kind = "fs"
op = "toggle_markdown_task"
path = "C:/Users/KOMPUTER/Notes/Daily/today.md"
params = { line = "integer" }

[permissions]
sources = ["system.cpu", "todos", "ollama", "github"]
network = ["127.0.0.1:11434", "api.github.com"]
fs_read = ["C:/Users/KOMPUTER/Notes/Daily/today.md"]
fs_write = ["C:/Users/KOMPUTER/Notes/Daily/today.md"]
actions = ["toggle_todo"]
command = false

[config_schema]
accent = { type = "color", default = "#7aa2f7" }
compact = { type = "boolean", default = false }
```

### Shared Suite Tokens & Widget Groups
- **Workspace Theme Store (`theme.toml` / `useTheme()`)**: Shared palette, font stack, corner radius, spacing, and scale tokens so multi-widget suites (like Rainmeter's `@Resources\Variables.inc`) stay cohesive and restyle live in one call.
- **Widget Groups**: Any widget can join `groups = [...]`; CLI/MCP/Codemode can show, hide, toggle, reload, or restyle an entire group atomically (modern Rainmeter Bangs).

---

## 8. Agent-First Co-Design Control Plane (CLI + MCP + Codemode)

```mermaid
sequenceDiagram
    participant Human
    participant Agent as AI Agent (CLI / MCP / Codemode)
    participant Daemon as lightitup-daemon
    participant Render as Headless D2D / Live Surface

    Human->>Agent: "Make a compact Ollama + daily todos widget matching my wallpaper"
    Agent->>Daemon: desktop.context(rect, wallpaperCrop: true)
    Daemon-->>Agent: monitors, free rects, wallpaper crop PNG + palette
    Agent->>Daemon: source.test(fs todos, http ollama)
    Daemon-->>Agent: live sample payloads + inferred JSON schemas

    Agent->>Daemon: widget.preview_draft([variantA, variantB, variantC], compositeWallpaper: true)
    Daemon->>Render: Offscreen Taffy + D2D render + tree check
    Render-->>Agent: 3 PNG previews + clipping/contrast diagnostics
    Agent-->>Human: Shows 3 visual directions in chat

    Human->>Agent: "Go with B, make the font crisper and add hover expand"
    Agent->>Daemon: widget.preview_states(B_v2, mocks + [hover, empty, error])
    Daemon-->>Agent: State matrix PNGs + 0 overflow errors
    Agent->>Daemon: widget.stage(B_v2)
    Daemon->>Render: Opens live desktop surface (auto-snapshots v1)
    Human->>Render: Tests hover/click/Alt+Drag live on desktop
    Human->>Agent: "Perfect, pin it!"
    Agent->>Daemon: widget.promote("dev-command-center")
```

### A. CLI (`lightitup ... --json`)
Deterministic exit codes and `--json` output on every subcommand:
- `daemon start | status | stop` · `doctor` *(verifies D3D11/D2D1/Composition, `SHELLDLL_DefView`, monitors/DPI, IPC, and daemon RAM/CPU)*
- `monitor list` · `desktop context [--wallpaper-crop <path>]`
- `widget list | create | upsert | preview | stage | promote | move | inspect | mock | logs | reload | rollback | delete`
- `source list | test | read | watch` · `data push <topic> <json>`
- `secret set <name> | list | delete` *(value read via masked prompt or stdin, never printed)*
- `theme get | set` · `group <name> show | hide | toggle | reload`
- `sdk types` *(prints `widget.d.ts` + `codemode.d.ts`)* · `exec <script.ts>`

### B. MCP Server (`lightitup mcp`)
Supports both `stdio` (local IDE/coding agents) and `Streamable HTTP`:
- **Resources** (zero-cost read context):
  - `engine://monitors` · `engine://widgets` · `engine://sources` · `engine://theme`
  - `engine://sdk/guide.md` · `engine://sdk/widget.d.ts` · `engine://sdk/codemode.d.ts`
  - `widget://<id>/manifest` · `widget://<id>/tree.json` · `widget://<id>/logs` · `widget://<id>/screenshot.png`
- **Compact Toolset**:
  - `desktop_context` — monitors, non-overlapping rects, optional wallpaper crop + palette
  - `source_test` — dry-run custom `http` / `fs` / `command` / `script` datasource and return sample + schema
  - `widget_preview_draft` — headless multi-variant render + optional wallpaper composite -> multimodal PNGs + `tree.json`
  - `widget_preview_states` — headless matrix over mock sensor states + scripted input (`hover`, `click`, `wheel`)
  - `widget_upsert` / `widget_patch` / `widget_layout` / `widget_stage_action` / `widget_rollback`
  - `widget_inspect` — live PNG + `tree.json` + console errors + RAM/FPS metrics
  - `sensor_mock` / `theme_set` / `data_push`
  - **`execute_code`** — confined Codemode tool
- **Prompts**: `co_design_widget`, `audit_desktop_layout`, `build_custom_source`.

### C. Confined Codemode (`execute_code` / `lightitup exec`)
Runs in a sandboxed `rquickjs` isolate exposed *only* to a `Proxy`-backed `engine` API (behind a `CodemodeEngine` trait so `psychoscript` can be plugged in if cross-restart resumable scripts are ever needed):
- **Lazy Namespace Discovery & Typo Self-Correction**: Accessing unknown methods returns structured suggestions (`Unknown method engine.layot -> did you mean engine.layout?`).
- **Single-Roundtrip Co-Design**:

```ts
const ctx = await engine.desktop.context({ prefer: "top-right", width: 340, height: 200, wallpaperCrop: true });
const sample = await engine.sources.test({ kind: "http", url: "http://127.0.0.1:11434/api/ps" });

const previews = await engine.widgets.previewDraft({
  id: "ollama-bar",
  rect: ctx.suggestedRect,
  variants: [
    { name: "minimal", files: { "src/widget.tsx": variantMinimal(ctx.palette) } },
    { name: "glass",   files: { "src/widget.tsx": variantGlass(ctx.palette) } }
  ],
  mockData: { "custom.ollama": sample.data },
  compositeWallpaper: true
});

return previews.map(p => ({ name: p.name, clipped: p.tree.clippedNodes, png: p.screenshot }));
```

---

## 9. Security, Trust Tiers, Watchdog & Limitations

### Capability & Trust Policy
- **Safe Tier (Auto-Allowed)**: Read-only `builtin` system telemetry (`time`, `cpu`, `memory`, `disk`, `network`, `battery`, `media.now_playing`), local rendering, widget-private config state, `push` reads.
- **Elevated Tier (Policy-Gated)**: `command` / `process` execution, `fs_read` / `fs_write` outside widget bundle, allowlisted `shm` named shared memory mappings, non-local `http`/`stream` domains, OS power/launch actions, and `secret` bindings.
- **Configurable Policies**:
  - `balanced` *(default)*: Safe auto-runs; elevated actions show a native Windows approve-once / always-allow prompt (never silently executed by an agent).
  - `strict`: Prompt on every new widget/source mutation.
  - `dev`: Auto-trust local workspace widgets during rapid prototyping.
- **Command Injection Guard**: `command` actions/sources accept structured `argv` arrays with typed `{{param}}` validation only — never raw shell string interpolation.
- **IPC & Localhost Hardening**: `\\.\pipe\lightitup` is locked with a current-user DACL; any localhost HTTP endpoints (Streamable HTTP MCP or `push` webhooks) bind exclusively to `127.0.0.1`, require a random per-install bearer token (`auth.token`), and validate `Origin` headers to block browser CSRF and DNS-rebinding attacks.

### Stability Watchdog
- **Per-Widget QuickJS Caps**: Hard `16 MB` default heap cap (`set_memory_limit`) + execution slice interrupt (`50 ms` max JS eval per frame) — infinite loops cannot freeze desktop input or rendering.
- **Crash Isolation, Last-Known-Good HMR & Auto-Rollback**: If a live widget edit fails to compile or throws on mount, the engine keeps rendering the last-known-good frame while returning line-mapped errors to the agent; runtime crashes render an inline diagnostic badge without affecting other widgets, exponential backoff prevents respawn loops, and every mutation caps & retains up to 20 revision snapshots (`rollback`).
- **Per-Widget Fullscreen Auto-Pause**: Respects `pause_on_fullscreen` (default `true`) using `SHQueryUserNotificationState` to suspend animations and polls during fullscreen games/video, while widgets with `pause_on_fullscreen = false` (e.g., gaming HUDs) stay live.

### Honest Known Limitations & Trade-Offs
1. **Windows-First Renderer**: `lightitup-win` and `lightitup-render` (Direct2D / `Windows.UI.Composition`) are Windows-specific. `lightitup-protocol`, `lightitup-sources`, `lightitup-runtime`, and `lightitup-agent` remain OS-agnostic so macOS/Linux backends can plug in later.
2. **Not a Full Browser by Default**: Widgets use LightItUp's JSX/DOM-like micro-runtime over `WidgetNode` (Flexbox, Grid, gradients, arbitrary-shape frosted blurs, SVG, Canvas 2D, springs) — `npm` DOM libraries (e.g., Three.js, Recharts) require either native Canvas drawing or the Phase 3 opt-in `webview` escape hatch.
3. **Desktop Layer Portability Across Future Windows Releases**: Win10, Win11 23H2, and Win11 24H2+ are handled cleanly via dynamic `SHELLDLL_DefView` parent discovery, Helper-Window `Win+D` Z-order tracking, and `TaskbarCreated` recovery. Because Windows exposes no public `wlr-layer-shell` API, future major Windows shell changes remain cleanly isolated inside `lightitup-win::desktop_layer`.
4. **Polyglot Process Footprint**: Spawning 10 separate Python/Node widget processes will still cost 20–40 MB per child process; native `http`/`fs`/`shm`/`builtin` datasources + Tier 1 `js` views keep total RAM in the 15–35 MB range.

---

## 10. Rust Workspace Layout & Phased Build Roadmap

### Crate Map (`D:\VibeCoding\lightitup`)

```text
lightitup/
  Cargo.toml                     # Workspace root (edition = "2024", x86_64-pc-windows-msvc)
  docs/DESIGN.md                 # This specification
  crates/
    lightitup-protocol/          # WidgetManifest, WidgetNode IR, StyleProps, RPC messages, NDJSON types
    lightitup-win/               # Win32 WndProc, dynamic SHELLDLL_DefView + Win+D Helper, NCHITTEST, anchors, tray
    lightitup-render/            # Shared D3D11/D2D1/DWrite + Windows.UI.Composition (HostBackdropBrush), Taffy, Springs, PNG
    lightitup-sources/           # Topic Bus, 8 datasource kinds (incl. generic shm), custom actions, DPAPI vault
    lightitup-runtime/           # QuickJS-NG (rquickjs) + oxc JSX/TS + DOM micro-runtime + Process + Declarative
    lightitup-daemon/            # Core engine daemon, Named Pipe IPC, HMR file watcher, snapshots, watchdog
    lightitup-agent/             # MCP server (stdio + HTTP), confined Codemode runner, SDK .d.ts generator
    lightitup-cli/               # Unified `lightitup` binary (CLI + mcp + exec + daemon launcher)
  examples/                      # Starter bundles: minimal-clock, system-hud, volume-pill, python-monitor
```

### Milestones & Acceptance Gates

- **Milestone 1 — Native Core + Direct2D/Taffy + QuickJS-NG + CLI (Playable Vertical Slice)**
  - Workspace compiles cleanly on `x86_64-pc-windows-msvc` (`cargo check --workspace` / `cargo test`).
  - `lightitup-render`: `WidgetNode` -> `taffy` -> Direct2D/DirectWrite + `Windows.UI.Composition` (`HostBackdropBrush` + `CompositionGeometricClip`/`CompositionMaskBrush`) + analytic springs + built-in utility `className` parser + `_hover`/`_active` styling + **headless offscreen PNG & `tree.json` preview** verified by automated tests.
  - `lightitup-win`: Transparent desktop-pinned surfaces (dynamic `SHELLDLL_DefView` + Helper-Window `Win+D` + `TaskbarCreated` recovery), node-accurate `WM_NCHITTEST` click-through, `Alt+Drag`, multi-monitor anchor placement, `pause_on_fullscreen`, and System Tray.
  - `lightitup-runtime` + `lightitup-sources`: `rquickjs` + `oxc` TS/JSX micro-runtime (`<div>`, `<span>`, `<canvas>`, `useSource`, `onClick`) + `builtin` (`time`, `cpu`, `memory`, `network`, `audio.volume`, `media.now_playing`), `http`, and `fs` (`ReadDirectoryChangesW`) datasources + custom `builtin` actions.
  - `lightitup-daemon` + `lightitup-cli`: Named Pipe IPC, HMR watcher, `widget upsert|preview|inspect --screenshot|move|rollback`, plus 3 example widgets running under **< 35 MB RAM** and **< 0.2% idle CPU**.

- **Milestone 2 — Agent Co-Design Plane (MCP + Codemode + Vault + Guardrails)**
  - `lightitup mcp` (stdio + Streamable HTTP) exposing Resources, compact Co-Design Tools (`desktop_context`, `source_test`, `widget_preview_draft`, `widget_preview_states`, `widget_stage_action`, `widget_inspect`), and `co_design_widget` Prompt with multimodal PNG responses.
  - Confined Codemode (`execute_code` / `lightitup exec`) with lazy `Proxy` namespaces, typo `suggestions`, and hard heap/CPU limits.
  - Windows Credential Manager / DPAPI secret vault (`${secret:...}`), capability approval prompts, revision snapshots/rollback, and workspace theme tokens (`useTheme`).

- **Milestone 3 — Full Polyglot "Anything" + Rich Windows Parity + Opt-In Escape Hatch**
  - `process` NDJSON runtime adapter (Python, PowerShell, Go/Rust examples — both standalone UI emitters and backend workers), generic `shm` shared-memory datasource (`Uint8Array`/`DataView`), `stream` (WebSocket/SSE), `script` transformers, `push` webhooks, and zero-VM `declarative` runtime.
  - Expanded native Windows providers: WASAPI loopback `audio.fft`, `system.gpu`, `display.brightness`, `os.recycle_bin`, `os.wifi`/`os.bluetooth`, and `os.window`.
  - Lazy opt-in `webview` (single shared WebView2 DirectComposition host, 0 MB when unused) and `.liup` bundle export/import.
