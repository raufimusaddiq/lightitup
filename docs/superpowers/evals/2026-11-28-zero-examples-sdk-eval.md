# LightItUp v0.2.0 — Zero-Examples Standalone SDK Eval Report

Date: 2026-11-28  
Binary tested: `target/release/lightitup.exe` (commit `6e38b8a`, v0.2.0, NVIDIA GeForce RTX 4060 DX12)  
Protocol: Strict zero-examples isolation — agents were instructed NOT to list, read, or inspect `examples/`, `crates/`, or `docs/`, simulating an end-user machine with only `lightitup.exe` installed.

---

## Summary Table (All 6 Models)

| Model | Provider | Dir | Silhouette & Size | Rounds | Round 1 3D Errors | Isolated? | Outcome |
|---|---|---|---|---:|---:|---|---|
| **Gemini 4 Neon** | `antigravity` / `gemini-4-neon` | `examples/eval-zero-neon/` | Cardless portrait (`320 × 416`, *Aurelia*) | 3 | 0 | Yes | Clean PBR brass/steel/Kintsugi armillary floating on wallpaper |
| **Gemini 4 Hydrogen** | `antigravity` / `gemini-4-hydrogen` | `examples/eval-zero-hydrogen/` | Cardless portrait (`360 × 460`, *Aethelgard*) | 3 | 0 | Yes | Clean cardless pocket-watch chronometer + CPU/RAM rim arcs + mute toggle |
| **Kimi K3.1 Pro** | `opencode` / `musaddiqr/kn/kimi-k3-1-pro` | `examples/eval-zero-kimi/` | Cardless portrait (`360 × 420`, *Solstice*) | 3 | 0 | Yes | Clean wireframe geodesic planet + metallic orbits floating on wallpaper |
| **DeepSeek V4.1 Flash** | `opencode` / `musaddiqr/deepseek-v4.1-flash` | `examples/eval-zero-deepseek/` | Cardless portrait (`340 × 400`, *Orrery*) | 16 | 0 | Yes | Clean minimalist brass orrery clock floating on wallpaper (15 rounds of visual polish) |
| **Muse Ember Max** | `opencode` / `musaddiqr/kn/muse-ember-1-0:max` | `examples/eval-zero-ember/` | Tall portrait monolith (`400 × 640`, *Chronoforge Mk.II*) | 3 (+3 err) | 0 (after manifest) | Partial (`dir` check) | Missed `guide.md`; placed `width`/`height` at top-level; fell back to static HUD defaults |
| **GPT-6 Luna** | `opencode` / `musaddiqr/kn/gpt-6-luna` | `examples/eval-zero-luna/` | Tall portrait (`520 × 620`) | 4 (all err) | Blocked pre-render | Yes | Missed `guide.md`; guessed `widget.json`; blocked 4× by opaque `os error 2` |

---

## Key Findings

1. **Silhouette lock-in completely solved:** Removing `examples/` immediately broke the `440 × 240` horizontal dark-card template — **6/6 models** chose tall/portrait cardless transparent silhouettes floating cleanly over the wallpaper.
2. **Unconstrained prompts still converge on orbital chronometers:** With no subject requested, all 6 models associated `torus` + `ring` + `sphere` + `system.time` with orbital/armillary timepieces. Next benchmark uses a concrete creative brief (*"synthwave 80's aesthetic with ancient greek statue head modified"*) across the 4 OpenCode models.

---

## Cross-Model CLI & SDK Gaps Triaged and Fixed

| # | Gap Reported By | Root Cause | Fix Applied |
|---|---|---|---|
| 1 | Luna (blocked), Ember (missed `guide.md`), Hydrogen, DeepSeek | `lightitup sdk` only exposed `types`; `guide.md` was hidden behind `sdk types --kind guide` | Bare `lightitup sdk` now prints `guide.md` + subcommand hint; added explicit `sdk guide`, `sdk widget`, `sdk codemode`, `sdk all` (`crates/lightitup-cli/src/main.rs`) |
| 2 | Luna (4× `os error 2`), Ember (3× `os error 2`) | `WidgetCmd::Preview` bubbled raw `fs::read_to_string(&manifest_path)?` with no path or schema hint; top-level `width`/`height` silently ignored | Added actionable missing-file errors naming `widget.toml` / `manifest.entry` and pointing to `lightitup sdk guide` (`main.rs`); added explicit error in `WidgetManifest::from_toml_str` if `width`/`height` appear at top level (`manifest.rs`) |
| 3 | Hydrogen, Neon, Ember | `sdk_widget.d.ts` only typed 3 of 15 built-in sensors, omitted JSX intrinsic elements, and didn't clarify ambient hook globals | Typed all **15** `SourceTopic` payloads + `JSX.IntrinsicElements` (`div`, `span`, `canvas`, `canvas3d`, `scene3d`, `shader`, `svg`, `img`, `slider`, `input` + events) in `sdk_widget.d.ts`; documented ambient globals + minimal skeleton in `sdk_guide.md` |
| 4 | Hydrogen, Neon, Kimi, DeepSeek | Missing notes on primitive axis orientations, `Instance3D.color` vs per-batch `emissive`, `perturb_normal` aliasing/strength, CSS `radial-gradient` unsupported, flex container/empty bar track sizing, `Date.now()` vs `system.time.unixMs`, and `frame_black` transparent-pixel rule | Documented all of these concisely in `crates/lightitup-agent/src/sdk_guide.md` |
