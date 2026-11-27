# LightItUp v0.2.0 — Synthwave 80s Greek Statue 3D Eval & Comparative Analysis

Date: 2026-11-28  
Binary tested: `target/release/lightitup.exe` (commit `e070ca7`, post-CLI/SDK fixes, NVIDIA GeForce RTX 4060 DX12)  
Prompt: *"synthwave 80's aesthetic with ancient greek statue head modified"*  
Isolation: Strict zero-examples (`lightitup sdk` + `lightitup sdk widget` + CLI introspection only; zero repo source/example reads).

---

## 1. Full 6-Model Scoreboard & Code Metrics

| Model | Dir | Size & Silhouette | Rounds | Final Diags | Lines | `ctx.geometry` | `instances` | `surface` Hooks | `sky` IBL | `actions` | Visual Craft | Widget Utility |
|---|---|---|---:|---|---:|---:|---:|---:|---:|---:|---|---|
| **Gemini 4 Neon** | `eval-synthwave-neon` | `360 × 460` cardless portrait | 4 | `[]` | **1,547** | **6** | **3** | **4** | 1 | **5** | **Best 3D sculpture** (anatomical bust, levitating crown, chrome visor w/ oscilloscope, laurel wreath) | **Weak** (clock, CPU/RAM/GPU & media controls squeezed into bright edges) |
| **Kimi K3.1 Pro** | `eval-synthwave-kimi` | `420 × 520` dark portrait | 3 | `[]` | 258 | 2 | 2 | 3 | 1 | 2 | **Best stylized balance** (split marble / cyber-wireframe chrome head, carved torus curls, clean sun & grid) | **Strong** (high-contrast top clock + clean bottom telemetry/media bar) |
| **DeepSeek V4.1 Flash** | `eval-synthwave-deepseek` | `380 × 500` cardless portrait | 8 | `[]` | 370 | 0 | 3 | 3 | 1 | 1 | Stylized primitive bust with strong shared marble/chrome/fracture WGSL shader & sun/grid | **Strong** (bold `23:59` clock, clear CPU/RAM, crisp 16-band FFT bars, mute chip) |
| **Inkling 2 Mini** | `eval-synthwave-inkling` | `400 × 600` tall portrait | 7 | `[]` | 245 | 2 | 0 | 3 | 1 | 1 | Strong synthwave environment (sun, halo, grid, mountains); symmetric lathe head reads like veined bowling pin | **Good** (clear bottom readout + mute button) |
| **Muse Ember Max** | `eval-synthwave-ember` | `360 × 520` cardless portrait | 3 | `[]` | 219 | 0 | 0 | 4 | 1 | 0 | Good purple grid floor & pedestal; stacked sphere/box face reads as pink cyber-clown + black square sun backdrop | **Fair** (readable bottom-left clock, overlapping top subtitle text) |
| **GPT-6 Luna** | `eval-synthwave-luna` | `420 × 420` cardless square | 2 | `[]` | 64 | 0 | 1 | 0 | 0 | 0 | Clean neon lighting & halo; stacked spheres read as pink/cyan egg with giant nose | **Weak** (low-contrast pink date on transparent bg, tiny bottom text) |

### First Major Takeaway: Our CLI/SDK Fixes Worked 100%
- **6 / 6 models** (including **GPT-6 Luna** and **Muse Ember Max**, which failed/missed `guide.md` in the previous eval) discovered `widget.toml` immediately from bare `lightitup sdk`, hit **zero manifest/entry `os error 2` failures**, and achieved **`diagnostics: []`, `warnings: []`, `clippedNodes: []`, `zeroSizedNodes: []`**.
- **6 / 6 models** broke completely out of the `440 × 240` card rut and out of the orbital-chronometer rut.

---

## 2. Why Not Every Model Performed as Well as Neon

The gap between Neon's sculpted classical bust (`Apollo '84`) and the other 5 models comes down to **5 concrete factors** — only two are model differences, and **three are engine/SDK leverage points we can improve**:

### Factor 1 — Organic 3D Sculpting Requires Procedural Mesh Engineering (The Biggest Gap)
- **Luna (64 lines, 0 `ctx.geometry`)**, **Ember (219 lines, 0 `ctx.geometry`)**, and **DeepSeek (370 lines, 0 `ctx.geometry`)** built a human head strictly from `sphere`, `icosphere`, `box`, and `cone`. Stacking 5–10 primitives cannot approximate continuous facial anatomy (nose bridge, brow ridge, cheeks, lips, jawline, neck) — it inevitably reads as a toy robot or Mr. Potato Head.
- **Inkling (245 lines, 2 `ctx.geometry`)** and **Kimi (258 lines, 2 `ctx.geometry`)** stepped up to custom `ctx.geometry` lathe/loft profiles, immediately improving silhouette coherence (especially Kimi's split marble/cyber design), yet symmetric revolution geometry still cannot sculpt cheeks, nose bridge, or lips cleanly.
- **Neon (1,547 lines, 6 `ctx.geometry`)** solved anatomy by brute-forcing a miniature CAD/sculpting engine directly inside `widget.tsx`: an asymmetric parametric UV heightfield for head/face/neck/shoulders, 30 swept 3D spline tubes for Hellenistic hair curls, a curved visor mesh, fluted Doric pedestal geometry, and instanced laurel leaves.
- **Lesson for LightItUp:** Asking every LLM to write 1,500 lines of raw indexed triangle-mesh math inside QuickJS is the wrong bar (even Neon tripped the QuickJS CPU slice timeout on Round 1a!). If the engine/SDK provides **built-in high-level geometry builders** (`lathe`, `loft`, `sweep/tube`, `extrude`, or metaball/SDF-to-mesh) *and/or* an easy local `.glb` asset workflow (`ctx.model`), a 200-line widget from Kimi, DeepSeek, Luna, or Ember can reach Neon-grade organic forms without 1,500 lines of trigonometry.

### Factor 2 — Visual Self-Critique Discipline After `diagnostics: []`
- Every single model cleared `diagnostics: []` within 1–2 rounds. The visual divergence happened *after* diagnostics turned green:
  - **Ember (3 rounds)** and **Luna (2 rounds)** stopped almost immediately once `diagnostics: []` succeeded, shipping obvious visual artifacts (floating gap above pedestal, opaque black square behind the sun, giant spherical nose, low-contrast text).
  - **Kimi (3 rounds)**, **Neon (4 rounds)**, **Inkling (7 rounds)**, and **DeepSeek (8 rounds)** actively inspected their rendered PNGs and fixed anatomy, lighting washout, inverted hair-curl winding, wireframe clutter, and camera framing.

### Factor 3 — PBR + IBL + Multi-Shader Material Depth vs Flat Primitives
- **Luna** used `0` WGSL `surface` hooks and `0` procedural `sky` IBL, so its primitives looked flat/plastic.
- **Neon, Kimi, DeepSeek, and Inkling** combined procedural HDR `sky` IBL with 3–4 bespoke WGSL `surface` hooks (veined Carrara marble, split marble/chrome cyber seams, oscilloscope visor reflection, sliced Outrun sun, distance-faded laser grid), elevating perceived quality far beyond raw geometry alone.

### Factor 4 — Where Neon Actually Lost: "Widget Utility" vs "3D Art Poster"
- Neon's *Apollo '84* won on 3D sculpting, **but lost the core purpose of a desktop widget**: its clock (`03:41`) was tiny in the top-right corner fighting a bright white halo, `CPU / RAM / GPU` was squished over bright neon grid lines at the very bottom, and media buttons sat on top of pink equalizer bars.
- **Kimi K3.1 Pro** (`APOLLO//86`) and **DeepSeek V4.1 Flash** (`ΑΠΟΛΛΩΝ`) both delivered **dramatically better widget usability** — bold, effortless 0.2-second clock readability, clear CPU/RAM/FFT telemetry, and uncluttered margins for native controls.

### Factor 5 — Remaining Concrete Engine & SDK Gaps Surfaced Across All 6 Models
1. **No organic sculpting / procedural mesh helpers** (DeepSeek, Luna, Ember): raw `Geometry3D` vertex/index arrays are too low-level for fast/compact models to sculpt organic forms; `lathe` / `tube` / `extrude` / metaball-SDF helpers (or `.glb` asset helpers) would dramatically raise the floor for all models.
2. **Missing `BuiltinActionOp` `args` payload schemas** (Kimi, Neon): `widget.d.ts` lists `audio.set_volume`, `audio.adjust_volume`, `display.set_brightness`, `os.launch`, etc. without documenting their exact `{ volume }`, `{ delta }`, `{ percent }`, `{ target }` argument shapes — Kimi literally dropped parameterized volume control because of this.
3. **Missing fullscreen `<shader>` / `ctx.shader(...)` WGSL contract** (Neon) + **`Surface` vs `Material3D` clarity** (Ember tried `o.emissiveIntensity` inside WGSL `Surface`, which only has `emissive: vec3f`).
4. **Missing QuickJS CPU slice budget & `normals` offload hint** (Neon hit CPU slice abort on Round 1a until it omitted `Geometry3D.normals` so Rust computed smooth normals natively).
5. **Minor API & CLI ergonomics** (DeepSeek):
   - Document `ring` outer radius prop name explicitly (`radius`, not `outerRadius`) in `sdk_widget.d.ts`.
   - Document when `canvas3d draw` re-runs (on every source poll / state change, driven by `[[sources]] interval_ms`, while WGSL `time` animates shaders).
   - Add `--mock @file.json` support (PowerShell quoting makes inline `--mock '{...}'` brittle).
   - Add a **Widget-First Hierarchy** rule in `sdk_guide.md` so 3D art frames the primary readout instead of burying it.
