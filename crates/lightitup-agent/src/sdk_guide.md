# LightItUp Agent Co-Design Guide

1. **Zero Aesthetic Lock-In:** Widgets start completely transparent (`background` unset unless specified). Design minimal floating typography, frosted glass cards, terminal HUDs, or `<canvas>` vector gauges freely.
2. **Authoring:** Export a default function component in `.tsx`/`.jsx`/`.js`:
   - 2D Elements: `<div>`, `<span>`, `<p>`, `<canvas>`, `<svg>`, `<img />`, `<slider />`, `<input />`.
   - 3D & WGSL Elements (`wgpu` DX12): `<canvas3d draw={(ctx) => ...} />`, `<scene3d camera={...} meshes={[...]} />`, `<shader wgsl="..." time={...} uniforms={[...]} audioBands={[...]} />` (`cube`, `box`, `sphere`, `icosphere`, `torus`, `cylinder`, `cone`, `octahedron`, `plane`, `ring`).
   - Styling: Mix utility classes (`className="flex flex-col gap-2 p-4 rounded-2xl bg-black/60"`) and CSS-like `style={{ ... }}` (gradients, `_hover`, springs). Inline `style` overrides `className`.
   - Data: Read live or mocked topics with `useSource("system.time")`, `useSource("system.cpu")`, etc.
3. **Closed-Loop Verification:** Always run `lightitup widget preview <dir> --out <png> --tree <tree.json> --json` (with `--mock` overrides for edge cases) and inspect the PNG + `clippedNodes` before presenting to the user.
