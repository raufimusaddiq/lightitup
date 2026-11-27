# LightItUp

**A native Windows desktop widget engine built in Rust** — combining Rainmeter's ultra-light footprint and wallpaper-pinned ergonomics with JSX/TSX + polyglot authoring, universal custom datasources, and an agent-first Co-Design control plane.

> **Status:** Early active development — **Milestone 1A** native vertical slice (headless Direct2D/DirectWrite + Taffy renderer, `oxc` + QuickJS-NG JSX micro-runtime, built-in OS telemetry sensors, Win32 monitor/DPI/desktop-host inspection, and CLI) is implemented and passing tests. Live desktop daemon surfaces, HMR, MCP server, and confined Codemode are in progress.

<p align="center">
  <img src="examples/minimal-clock/preview.png" alt="Minimal Clock widget rendered headless by LightItUp Direct2D" width="360" />
  <br />
  <sub><code>examples/minimal-clock</code> rendered natively via <code>oxc</code> &rarr; <code>rquickjs</code> &rarr; <code>taffy</code> &rarr; Direct2D / DirectWrite (no browser engine).</sub>
</p>

---

## Core Principles

- **Native, Light, and Fast by Default:** A single Rust daemon renders widgets directly with **Direct2D / DirectWrite / `Windows.UI.Composition`** (`HostBackdropBrush` + arbitrary-shape blur) and **Taffy** Flexbox/Grid. No Chromium or WebView2 process unless a widget explicitly opts into the lazy escape hatch.
- **Zero Lock-In Across Every Layer:** Write widgets in **JSX/TSX** (default, via `oxc` + embedded QuickJS-NG), or bring planned **polyglot NDJSON processes** (Python, PowerShell, Go, Rust) and **zero-VM declarative TOML/JSON**. Style with utility classes, inline style objects, SVG, Canvas 2D primitives, and analytic springs.
- **Minimal Universal Core:** Zero hardcoded app-specific integrations (no bundled RTSS, HWiNFO, Obsidian, or Docker adapters). Instead, LightItUp exposes universal OS primitives (`builtin`, `http`, `stream`, `fs`, `shm`, `script`, `command`, `push`) so humans and AI agents compose any integration on demand without bloating the daemon.
- **Agent-First Closed Loop:** Headless PNG capture, layout/overflow `tree.json` inspection, `--mock` sensor overrides, structured `--json` CLI output, MCP server, and a confined Codemode sandbox let agents verify visuals instead of coding blind.

---

## Target Performance Budgets (12 Simultaneous Active Widgets)

| Metric | Target Budget | Notes |
|---|---:|---|
| **Total RAM (12 widgets)** | **15 – 35 MB** | Single native daemon process; 0 Chromium processes unless `webview` opt-in used |
| **Idle CPU** | **< 0.1%** | Event-driven dirty invalidation; 0 frames rendered when state & springs are idle |
| **Daemon Cold Start** | **< 50 ms** | Native Rust binary + lazy sensor initialization |
| **Widget Hot-Reload (HMR)** | **< 5 ms** | Fast `oxc` strip/transpile + QuickJS-NG re-eval + dirty-rect repaint |
| **Headless PNG Preview** | **~1 – 5 ms** | Direct2D offscreen render + PNG encode + `tree.json` |
| **Release Binary Size** | **~5 – 10 MB** | Lean Rust dependencies + Windows inbox graphics/COM APIs |

---

## Quick Start

### Prerequisites

- **OS:** Windows 10 or Windows 11 (`x86_64-pc-windows-msvc`)
- **Toolchain:** [Rust](https://rustup.rs/) (Edition 2024) + Visual Studio Build Tools / Windows SDK

### Verify & Run Locally

```powershell
# Run workspace unit and smoke tests
cargo test --workspace

# Check Win32 desktop host (SHELLDLL_DefView), monitors/DPI, and Direct2D GPU readiness
cargo run -p lightitup-cli -- doctor --json

# List connected monitors, bounds, work areas, and DPI scale factors
cargo run -p lightitup-cli -- monitor list --json

# List and sample built-in OS telemetry datasources
cargo run -p lightitup-cli -- sensor list --json
cargo run -p lightitup-cli -- sensor read system.cpu --json

# Render a widget bundle headlessly to PNG + layout tree JSON
cargo run -p lightitup-cli -- widget preview examples/minimal-clock `
  --out target/minimal-clock.png `
  --tree target/minimal-clock.tree.json `
  --json

# Print TypeScript authoring definitions for widgets or agents
cargo run -p lightitup-cli -- sdk types --kind widget
```

---

## Example Widget (`examples/minimal-clock`)

Widgets pair a manifest ([`widget.toml`](examples/minimal-clock/widget.toml)) with an entrypoint such as [`src/widget.tsx`](examples/minimal-clock/src/widget.tsx):

```tsx
export default function MinimalClock() {
  const now = useSource("system.time");
  const cpu = useSource("system.cpu");
  const mem = useSource("system.memory");

  return (
    <div
      className="flex flex-col items-end justify-center p-5 rounded-3xl bg-black/55 border border-white/15"
      style={{ width: 360, height: 176, gap: 10 }}
    >
      <div className="flex flex-col items-end" style={{ gap: 2 }}>
        <span style={{ fontFamily: "Segoe UI Variable Display", fontSize: 64, fontWeight: 200 }}>
          {now?.timeHm ?? "00:00"}
        </span>
        <span className="text-xs font-medium tracking-widest text-white/75">
          {(now?.dateDisplay ?? "LIGHTITUP").toUpperCase()}
        </span>
      </div>

      <div className="flex flex-row items-center justify-between w-full pt-2" style={{ gap: 12 }}>
        <canvas
          width={140}
          height={18}
          draw={(ctx) => {
            const bars = (cpu?.cores ?? []).slice(0, 12).map((v) => Math.max(0.08, v / 100));
            ctx.bars(0, 0, 140, 18, bars, {
              gap: 3,
              radius: 2,
              fill: "linear-gradient(180deg, #7aa2f7 0%, #38bdf8 100%)",
            });
          }}
        />
        <span className="text-xs font-medium text-white/80 tabular-nums" style={{ fontFamily: "Consolas" }}>
          {`CPU ${Math.round(cpu?.usage ?? 0)}%  ·  RAM ${Math.round(mem?.usagePercent ?? 0)}%`}
        </span>
      </div>
    </div>
  );
}
```

---

## Workspace Layout

See [`docs/DESIGN.md`](docs/DESIGN.md) for the full architecture, COM/WinRT threading model, protocol schemas, and design rationale.

| Crate | Responsibility |
|---|---|
| `lightitup-protocol` | `WidgetManifest`, `WidgetNode` scene IR, style structs, JSON-RPC / NDJSON schemas |
| `lightitup-win` | Win32 desktop host (`SHELLDLL_DefView`), monitor/DPI enumeration, `Win+D` helper, click-through, tray |
| `lightitup-render` | Taffy Flexbox/Grid layout, utility class & color parser, analytic springs, Direct2D / DirectWrite / PNG renderer |
| `lightitup-sources` | Topic bus and OS telemetry datasources (expandable with `http`, `stream`, `fs`, `shm`, `script`, `command`, `push`) |
| `lightitup-runtime` | `oxc` TypeScript/JSX transpiler + QuickJS-NG (`rquickjs`) JSX/DOM micro-runtime |
| `lightitup-daemon` | Engine daemon lifecycle, Named Pipe IPC, HMR file watcher, revision snapshots, watchdog |
| `lightitup-agent` | Agent SDK `.d.ts` / authoring guides, upcoming MCP server (`stdio` + HTTP), and confined Codemode |
| `lightitup-cli` | Unified `lightitup` binary (`doctor`, `monitor`, `sensor`, `widget`, `sdk`) |

---

## Roadmap & Status

### Milestone 1A — Native Vertical Slice (Current)
- [x] Cargo workspace (`edition = "2024"`, `x86_64-pc-windows-msvc`) and protocol crate
- [x] Win32 desktop host (`SHELLDLL_DefView`) & monitor/DPI diagnostics (`doctor`, `monitor list`)
- [x] `oxc` JSX/TS transpiler + `rquickjs` QuickJS-NG micro-runtime (`<div>`, `<span>`, `<canvas>`, `useSource`)
- [x] Taffy Flexbox/Grid + Direct2D/DirectWrite headless PNG + `tree.json` overflow inspection
- [x] Built-in OS telemetry (`system.time`, `system.cpu`, `system.memory`, `system.network`) + `--mock` overrides
- [x] Unified CLI (`lightitup`) + [`examples/minimal-clock`](examples/minimal-clock)

### Milestone 1B — Live Desktop Daemon & Composition
- [ ] Live Win32 desktop-pinned windows (`SHELLDLL_DefView` + Helper-Window `Win+D` + `TaskbarCreated` recovery)
- [ ] `Windows.UI.Composition` `HostBackdropBrush` acrylic/mica & custom frosted blur shapes
- [ ] Node-accurate `WM_NCHITTEST` click-through, `Alt+Drag`, anchor placement, `pause_on_fullscreen`, System Tray
- [ ] Named Pipe IPC (`\\.\pipe\lightitup`), < 5 ms HMR file watcher, `http` & `fs` datasources, `widget upsert|move|rollback`

### Milestone 2 — Agent Co-Design Plane
- [ ] `lightitup mcp` (`stdio` + Streamable HTTP) with `desktop_context`, `widget_preview_draft`, `widget_stage_action`, `widget_inspect`
- [ ] Confined Codemode (`execute_code` / `lightitup exec`) with lazy `Proxy` namespaces & typo suggestions
- [ ] Windows DPAPI / Credential Manager secret vault (`${secret:...}`), capability prompts, revision snapshots, shared `useTheme` store

### Milestone 3 — Polyglot Runtimes & Full Windows Parity
- [ ] External `process` NDJSON runtime (Python, PowerShell, Go/Rust) & zero-VM `declarative` TOML/JSON runtime
- [ ] `shm` shared memory (`Uint8Array`/`DataView`), `stream` (WebSocket/SSE), `script` transformers, `push` webhooks
- [ ] Expanded Windows providers (WASAPI loopback `audio.fft`, GPU, SMTC media, brightness, Wi-Fi/Bluetooth)
- [ ] Lazy opt-in `webview` (shared WebView2 DirectComposition host, 0 MB when unused) & `.liup` bundle export/import

---

## License

[MIT](Cargo.toml)
