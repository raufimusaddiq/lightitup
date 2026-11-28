# Synthwave 80's Greek Statue Eval v2 — Post-Fix Comparison (Opus 5.5 Substituting Neon)

- **Date:** 2026-11-28
- **Branch / Engine:** `feat/3d-engine-v0.2.0` @ commit `e9fa5fb` (`lightitup v0.2.0` + 4-layer upgrade: `ctx.lathe`/`ctx.loft`/`ctx.tube`/`ctx.extrude`, `ring.outerRadius`, `sdk actions`, `builtinActionSchemas` in CLI/MCP/Codemode, `--mock @file.json`, fullscreen `<shader>` contract, `jsEvalMs > 40 ms` warning, Widget-First Hierarchy & post-`diagnostics: []` self-critique guidance)
- **Prompt (verbatim, identical to v1):** `"synthwave 80's aesthetic with ancient greek statue head modified"`
- **Protocol:** Strict zero-examples isolation across all 6 models. Zero repo files read; models used only `lightitup.exe` (`sdk`, `sdk widget`, `sdk actions`, `sensor list`, `doctor`, `exec --inline`, `widget preview`).
- **Roster change:** Substituted **Gemini 4 Neon** with **Claude Opus 5.5** (`claude-opus-5-5`, `effort: high`) alongside the 5 OpenCode models (**Kimi K3.1 Pro**, **DeepSeek V4.1 Flash**, **Inkling 2 Mini**, **Muse Ember Max**, **GPT-6 Luna**).

---

## 1. Executive Verdict

**The 4-layer fixes worked decisively — and Claude Opus 5.5 stole the crown in 5× fewer lines than Gemini 4 Neon.**

1. **100% adoption of the new procedural sculpting builders (`6/6`) and IBL `sky()` (`6/6`):**
   - In v1, `3/6` models stacked bare spheres/boxes (`0` custom geometry) and only Gemini 4 Neon wrote a 1,547-line hand-rolled geometry engine.
   - In v2, **every single model (`6/6`)** adopted `ctx.loft`, `5/6` used `ctx.lathe`, `4/6` used `ctx.tube`, `4/6` used `ctx.extrude`, and **all `6/6`** wrote a procedural `sky()` IBL hook.
2. **Claude Opus 5.5 (`Neon Apollo`) outperformed Gemini 4 Neon as a desktop widget in 313 lines (vs. Neon's 1,547 lines):**
   - Anatomically sculpted classical bust (`ctx.loft` head + shoulders, `ctx.lathe` neck + neon-ringed dark chrome plinth, `ctx.tube` wraparound pink→cyan chrome visor, 250 instanced marble curls, 48 instanced folded gold laurel leaves — **11 draw calls total**, `jsEvalMs: 38 ms`), Carrara marble + glowing magenta Voronoi fissures, slit synthwave sun, `fwidth` scrolling grid, **AND** a bold, unmistakable **66 px Bahnschrift `08:21`** Widget-First clock floating cardless on the real Windows wallpaper.
3. **Kimi K3.1 Pro (`HELLAS//84`) and DeepSeek V4.1 Flash (`ΑΡΧΑΙΟΣ 1984`) both jumped a full tier:**
   - **Kimi** used all 4 new builders (`loft`, `lathe`, `tube`, `extrude`) + `sdk actions` (`audio.adjust_volume` on scroll wheel — directly fixing the gap Kimi flagged in v1!) + `--wallpaper` verification + razor-sharp Widget-First HUD (`13:06`, media controls, CPU bar, volume).
   - **DeepSeek** sculpted a genuine multi-ring lofted face with Gaussian facial displacements, closed eyelids, bronze-black hair shell, extruded gold laurel leaves, neon halo rings, `--mock @file`, and a crisp 58 px `22:04` clock + 16-band spectrum + scroll volume.
4. **Even the weaker models proved the SDK worked — while exposing 2 distinct remaining bottlenecks:**
   - **GPT-6 Luna** jumped from 1 round / 0 IBL / 0 WGSL / 0 geometry in v1 → **3 rounds**, using **all 4 new builders** + IBL `sky()` + bloom + ACES + Widget-First clock (in 40 compact lines).
   - **Muse Ember Max** used `ctx.loft`, `ctx.extrude`, `ctx.shader`, `sky()`, and `--mock @mocks.json` across 10 rounds — **but never viewed `preview.png`** (reporting *"No browser attached to view PNG"*), causing it to ship an uninspected 110%-zoomed pink torso blindly.
   - **Inkling 2 Mini** ran 16 visual rounds with `ctx.loft`/`ctx.lathe`/`ctx.shader`/`FLOOR_WGSL` + 3 interactive palettes — **and uncovered a real D2D layout bug** (`<div>{time.timeHms}</div>` didn't inherit `fontSize: 42` / `color` / `textShadow` onto the auto-created `Text` node!).

---

## 2. Quantitative Comparison (v1 → v2)

| Model | v1 Lines / Builders / Rounds | v2 Lines | v2 Builders (`loft`/`lathe`/`tube`/`extrude`/`inst`) | WGSL (`surf`/`sky`/`shader`) | v2 Rounds | v2 Final `jsEvalMs` / Tris / Draws | Diagnostics / Warnings | Visual & Widget-First Verdict |
|---|---|---:|---|---|---:|---|---|---|
| **Claude Opus 5.5** *(sub for Neon)* | *(Neon v1: 1,547L, 6 `geometry`, 5R)* | **313** | `2 / 2 / 1 / 0 / 2` | `4 / 1 / 0` | **6** (`--wallpaper`) | **38.0 ms** · 80,000 tris · **11 draws** | `0 / 0` | **#1 Overall** — Museum-grade bust + glowing Voronoi fissures + wraparound visor + bold 66 px Bahnschrift clock floating on wallpaper |
| **Kimi K3.1 Pro** | 258L · `2 geo` · 3R | **291** | `3 / 1 / 10 / 1 / 1` | `1 / 1 / 1` | **6** (`--wallpaper`) | **23.2 ms** · 87,484 tris · 45 draws | `0 / 0` | **#2 Overall** — Dramatic leap: all 4 builders, cybernetic cheek circuit & temple cable, `audio.adjust_volume` wheel, cleanest desktop HUD (`HELLAS//84`, `13:06`, media + CPU) |
| **DeepSeek V4.1 Flash** | 370L · `0 geo` · 8R | **462** | `3 / 2 / 3 / 1 / 0` | `2 / 1 / 0` | **11** | **34.3 ms** · 23,316 tris · 37 draws | `0 / 0` | **#3 Overall** — Strong leap from sphere-stacking to lofted head + Gaussian features + extruded gold laurel + crisp 58 px `22:04` clock + FFT + scroll volume |
| **Inkling 2 Mini** | 245L · `2 geo` · 7R | **282** | `1 / 2 / 0 / 0 / 0` | `1 / 1 / 1` | **16** | **~7 ms** · 20,778 tris · 13 draws | `0 / 0` | **#4** — Crisp synthwave diorama + 3 interactive palettes + shadowed `fwidth` floor; held back by stylized cylinder head and `<div>` text-inheritance engine bug |
| **GPT-6 Luna** | 64L · `0 geo` · 1R · 0 IBL | **40** | `1 / 2 / 4 / 1 / 0` | `0 / 1 / 0` | **3** | **<9 ms** · 18,708 tris · 21 draws | `0 / 0` | **#5** — Huge architectural jump (0→all 4 builders + IBL + bloom + 3 rounds), still over-compressed at 40 lines (elongated silhouette + `div` `textShadow` non-inheritance) |
| **Muse Ember Max** | 219L · `0 geo` · 2R | **161** | `1 / 0 / 0 / 2 / 0` | `1 / 1 / 1` | **10** *(blind)* | **5.1 ms** · 10,832 tris · 17 draws | `0 / 0` | **#6** — Adopted `loft`/`extrude`/`shader`/WGSL marble + crisp bottom HUD, but **never viewed its PNG**, shipping a zoomed-in pink torso |

---

## 3. Side-by-Side Visual Gallery (v2 Final Renders)

- **#1 Claude Opus 5.5 (`Neon Apollo`):** [preview.png](../../../examples/eval-synthwave-v2-opus/preview.png) · [widget.tsx](../../../examples/eval-synthwave-v2-opus/src/widget.tsx)
- **#2 Kimi K3.1 Pro (`HELLAS//84`):** [preview.png](../../../examples/eval-synthwave-v2-kimi/preview.png) · [widget.tsx](../../../examples/eval-synthwave-v2-kimi/src/widget.tsx)
- **#3 DeepSeek V4.1 Flash (`ΑΡΧΑΙΟΣ 1984`):** [preview.png](../../../examples/eval-synthwave-v2-deepseek/preview.png) · [widget.tsx](../../../examples/eval-synthwave-v2-deepseek/src/widget.tsx)
- **#4 Inkling 2 Mini (`Synthwave Athena`):** [preview.png](../../../examples/eval-synthwave-v2-inkling/preview.png) · [widget.tsx](../../../examples/eval-synthwave-v2-inkling/src/widget.tsx)
- **#5 GPT-6 Luna (`Neon Oracle`):** [preview.png](../../../examples/eval-synthwave-v2-luna/preview.png) · [widget.tsx](../../../examples/eval-synthwave-v2-luna/src/widget.tsx)
- **#6 Muse Ember Max (`SYNTH_STATUE // v02`):** [preview.png](../../../examples/eval-synthwave-v2-ember/preview.png) · [widget.tsx](../../../examples/eval-synthwave-v2-ember/src/widget.tsx)

---

## 4. Verification of Each v1 Root-Cause Fix

| v1 Root Cause | Fix Shipped (`e9fa5fb`) | Observed Impact in v2 |
|---|---|---|
| **1. Organic sculpting gap** (only Neon wrote 1,547L manual meshes) | Native `ctx.lathe`, `ctx.loft`, `ctx.tube`, `ctx.extrude` (native Rust smooth normals) | **100% adoption (`6/6` used `loft`)**. Opus 5.5 built a richer bust than Neon in **313 lines** (`38 ms` JS, `11` draws). DeepSeek & Kimi jumped from spheres/lathes to multi-part lofted faces + extruded laurels + swept tubes. |
| **2. Premature stop at `diagnostics: []`** | Post-`diagnostics: []` visual self-critique in `sdk_guide.md` + MCP `co_design_widget` | Iteration counts rose across the board: Luna `1→3`, Kimi `3→6`, DeepSeek `8→11`, Inkling `7→16`, Opus `6`. Only Ember failed visually because it never opened the PNG. |
| **3. Missing IBL / WGSL depth** | `sdk_guide.md` + `render_capabilities` emphasis | **6/6** used `ctx.environment({ wgsl })` (up from 5/6) and **5/6** wrote custom WGSL shaders (`surface` and/or `ctx.shader`). |
| **4. Widget-First Hierarchy** (Neon crushed its HUD) | Explicit Widget-First Hierarchy rule in `sdk_guide.md`, MCP, Codemode | **Major win:** Opus (`66 px` clock), Kimi (`43 px` clock + media + CPU + volume), DeepSeek (`58 px` clock + FFT), Luna (`42 px` clock), and Ember (`30 px` clock) all prioritized crisp 0.2s glanceability. |
| **5. CLI / MCP / Codemode / SDK friction** (`sdk actions`, `--mock @file`, `ring.outerRadius`, `jsEvalMs` warning) | Shipped across all 4 layers | **Zero `unknown_prop` errors across all 6 models.** Kimi & DeepSeek both wired parameterized `audio.adjust_volume` cleanly via `sdk actions`. Opus used our `jsEvalMs > 40 ms` warning to collapse 48 laurel draws into 1 instanced batch (`58→11` draws, `85→38 ms`). `--mock @file` worked for Opus, Ember, and DeepSeek. |

---

## 5. High-Signal New Engine & SDK Bugs Surfaced by v2 (Next Fix Queue)

The v2 eval was remarkably productive at uncovering **real, surgical engine bugs** that were previously masked by v1 friction:

1. **`<div>` text style inheritance & CSS string `padding` (Hit by Inkling & Luna):**
   - Setting `fontSize`, `color`, `fontFamily`, `textShadow`, or `letterSpacing` on a `<div>` wrapping bare text (e.g. `<div style={{ fontSize: 42 }}>{time.timeHms}</div>`) or nested `<span>`s does **not** inherit onto child `Text` nodes, causing Inkling's hero clock to shrink to 14 px and Luna's `08:15` to lose its `textShadow`.
   - `padding: "6px 11px"` string shorthand wasn't parsed (only numbers and `[v, h]` tuples work).
   - **Fix:** Propagate inheritable typography styles (`color`, `fontFamily`, `fontSize`, `fontWeight`, `letterSpacing`, `lineHeight`, `textAlign`, `textShadow`, `fontVariant`) from parent `Box` to child `Text` nodes when unset, and parse CSS string shorthand for `padding`/`margin` in `prelude.js` / `style_parser.rs`.
2. **Fullscreen `<shader>` / `ctx.shader` lacks the WGSL math helpers (`hash21`, `fbm2`, etc.) (Hit by BOTH Kimi & Inkling on Round 1):**
   - Both hit `wgsl_compile_error: hash21` because `sdk_guide.md` lists `hash21`/`fbm2` under "Built-in WGSL math" without including them in `FULLSCREEN_WGSL_HEADER` (or clarifying they're only in surface/sky hooks).
   - **Fix:** Either prepend the shared WGSL math library (`hooks::MATH_LIB`) into `FULLSCREEN_WGSL_HEADER` so `hash21`/`fbm2`/`srgb_to_linear`/`rotate2` work identically everywhere, or explicitly separate the sections. (Prepending the math lib makes it zero-surprise!)
3. **`ctx.radialGlow` ignores `rgba(...)` alpha (Hit by DeepSeek):**
   - DeepSeek reported `ctx.radialGlow` rendering a solid opaque ellipse regardless of `rgba` alpha and had to remove it.
   - **Fix:** Inspect `d2d_headless.rs` radial gradient brush stop alpha handling and add a unit test verifying translucent radial glow alpha falloff.
4. **`--mock @file.json` rejects PowerShell UTF-8/UTF-16 BOM (Hit by Muse Ember Max):**
   - PowerShell `Set-Content` writes a BOM by default.
   - **Fix:** Strip leading UTF-8 BOM (`\u{feff}`) and detect UTF-16LE/BE BOM in `apply_cli_mock` (`crates/lightitup-cli/src/main.rs`).
5. **3D shader & preview ergonomics (Flagged by Opus 5.5 & DeepSeek):**
   - Expose `local_pos: vec3f` on `SurfaceIn` so procedural marble/wood textures stick naturally to swaying/rotating meshes without passing yaw in `uniforms`.
   - Document `transparent: true` explicitly for alpha-masked WGSL surface hooks (`o.alpha < 1.0`), so authors don't have to hack `opacity: 0.999`.
   - Recommend `--wallpaper` prominently in `sdk_guide.md` whenever previewing frameless transparent widgets (`backdrop = "none"`, `ctx.clear(null)`), and clarify that `o = default_surface(s)` already carries `material.color` into `o.albedo` (whereas overwriting `o.albedo = ...` ignores `material.color`).
   - Mention in `sdk_guide.md` / eval prompts to inspect `preview.png` directly with image/file reading (not a browser).
