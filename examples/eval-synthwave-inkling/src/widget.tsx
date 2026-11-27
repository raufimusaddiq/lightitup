// Synthwave 80's: a Greek statue head, modified â€” chrome tiara, neon halo,
// magenta/cyan emissive eyes, retro grid floor and striped sun.

function makeSunGeometry() {
  const SEG = 72;
  const positions = [0, 0, 0];
  const uvs = [0.5, 0.5];
  const indices = [];
  for (let i = 0; i < SEG; i++) {
    const a = (i / SEG) * Math.PI * 2;
    const x = Math.cos(a);
    const y = Math.sin(a);
    positions.push(x, y, 0);
    uvs.push(0.5 + 0.5 * x, 0.5 + 0.5 * y);
  }
  for (let i = 0; i < SEG; i++) {
    indices.push(0, i + 1, ((i + 1) % SEG) + 1);
  }
  return { positions, uvs, indices };
}

const PROFILE = [
  [-2.0, 0.24], [-1.6, 0.26], [-1.15, 0.40], [-0.9, 0.46], [-0.35, 0.66], [0.05, 0.76],
  [0.45, 0.77], [0.7, 0.70], [1.0, 0.60], [1.2, 0.42], [1.35, 0.0],
];

function profileRadius(y) {
  if (y <= PROFILE[0][0]) return PROFILE[0][1];
  for (let i = 1; i < PROFILE.length; i++) {
    if (y <= PROFILE[i][0]) {
      const [y0, r0] = PROFILE[i - 1];
      const [y1, r1] = PROFILE[i];
      const t = (y - y0) / (y1 - y0);
      return r0 + (r1 - r0) * t;
    }
  }
  return 0;
}

function makeHeadGeometry() {
  const ROWS = 44;
  const COLS = 52;
  const positions = [];
  const indices = [];
  for (let r = 0; r < ROWS; r++) {
    const t = r / (ROWS - 1);
    const y = -2.0 + t * (1.35 + 2.0);
    const radius = profileRadius(y);
    for (let c = 0; c < COLS; c++) {
      const a = (c / COLS) * Math.PI * 2;
      positions.push(Math.cos(a) * radius, y, Math.sin(a) * radius * 0.86);
    }
  }
  for (let r = 0; r < ROWS - 1; r++) {
    for (let c = 0; c < COLS; c++) {
      const a = r * COLS + c;
      const b = r * COLS + ((c + 1) % COLS);
      const d = (r + 1) * COLS + c;
      const e = (r + 1) * COLS + ((c + 1) % COLS);
      indices.push(a, d, b);
      indices.push(b, d, e);
    }
  }
  return { positions, indices };
}

const SKY_WGSL = `
fn sky(dir: vec3f) -> vec3f {
  let t = clamp(dir.y, -1.0, 1.0);
  let hor = srgb_to_linear(vec3f(1.0, 0.42, 0.15));
  let mid = srgb_to_linear(vec3f(0.52, 0.14, 0.52));
  let top = srgb_to_linear(vec3f(0.11, 0.04, 0.24));
  var col = mix(hor, mid, smoothstep(-0.05, 0.35, t));
  col = mix(col, top, smoothstep(0.30, 0.90, t));
  let dsun = max(dot(normalize(dir), normalize(vec3f(0.0, 0.32, -1.0))), 0.0);
  col += srgb_to_linear(vec3f(1.0, 0.35, 0.20)) * pow(dsun, 5.0) * 0.55;
  let st = hash21(floor(dir * 160.0).xy + floor(dir * 160.0).z);
  let star = step(0.992, st) * smoothstep(0.22, 0.55, dir.y);
  col += vec3f(1.0, 0.94, 0.82) * star * 0.85;
  return col;
}
`;

const SUN_WGSL = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let gt = clamp(s.uv.y, 0.0, 1.0);
  o.albedo = srgb_to_linear(mix(vec3f(1.0, 0.32, 0.55), vec3f(1.0, 0.78, 0.25), gt));
  o.emissive = srgb_to_linear(mix(vec3f(1.0, 0.30, 0.52), vec3f(1.0, 0.82, 0.32), gt)) * (1.7 + s.params[0].x * 1.0);
  o.roughness = 0.9;
  o.metalness = 0.0;
  let gap = mix(0.10, 0.50, pow(1.0 - gt, 1.4));
  if (fract(gt * 9.0) < gap) { o.alpha = 0.0; }
  return o;
}
`;

const GRID_WGSL = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  o.albedo = srgb_to_linear(vec3f(0.05, 0.02, 0.14));
  o.roughness = 0.6;
  o.metalness = 0.0;
  o.emissive = vec3f(0.0);
  let px = s.world_pos.x * 0.5;
  let pz = s.world_pos.z * 0.5;
  let v1 = 1.0 - abs(fract(px) - 0.5) * 2.0;
  let v2 = 1.0 - abs(fract(pz) - 0.5) * 2.0;
  let w1 = fwidth(px) * 1.4;
  let w2 = fwidth(pz) * 1.4;
  let line1 = smoothstep(0.88 - w1, 0.88 + w1, v1);
  let line2 = smoothstep(0.88 - w2, 0.88 + w2, v2);
  let grid = min(line1 + line2, 1.0);
  let pulse = 0.85 + min(s.params[0].x, 1.4) * 0.55;
  o.emissive = srgb_to_linear(vec3f(0.05, 0.9, 1.0)) * grid * pulse;
  return o;
}
`;

const MARBLE_WGSL = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let veins = fbm2(vec2f(s.world_pos.x * 3.0 + s.world_pos.y * 1.6, s.world_pos.z * 3.0), 4);
  let v = smoothstep(0.30, 0.78, abs(veins));
  o.albedo = srgb_to_linear(vec3f(0.80, 0.78, 0.74)) * (0.92 + 0.10 * veins);
  o.albedo = mix(o.albedo, srgb_to_linear(vec3f(0.46, 0.44, 0.42)), v * 0.55);
  o.roughness = 0.40;
  o.metalness = 0.03;
  o.emissive = vec3f(0.0);
  return o;
}
`;

export default function Widget() {
  const time = useSource("system.time");
  const fft = useSource("audio.fft");
  const cpu = useSource("system.cpu");
  const mem = useSource("system.memory");
  const gpu = useSource("system.gpu");
  const vol = useSource("audio.volume");
  const mute = useAction("toggle_mute");

  const t = Number(time.unixMs || Date.now()) / 1000;
  const bands = (fft && fft.bands) ? fft.bands : [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
  let sum = 0;
  for (let i = 0; i < bands.length; i++) sum += bands[i];
  const avg = sum / bands.length;
  const snap = 0.5 + avg * 0.8;

  return (
    <div style={{ position: "relative", width: 400, height: 600, overflow: "hidden" }}>
      <canvas3d
        width={400}
        height={600}
        draw={(ctx) => {
          ctx.camera([0, 0.2, 5.9], [0, -0.2, 0], { fov: 46 });
          ctx.clear(null);
          ctx.environment({ wgsl: SKY_WGSL, background: true, intensity: 0.85 });
          ctx.fog({ color: "#1c0a34", near: 10, far: 26 });
          ctx.toneMapping("neutral");
          ctx.exposure(1.15);
          ctx.bloom({ threshold: 0.85, strength: 0.5 + avg * 0.45, radius: 0.45 });

          ctx.light("directional", { position: [4, 5.5, 3.5], intensity: 2.2, color: "#ffc37e", castShadow: true, shadowBias: -0.0004 });
          ctx.light("hemisphere", { color: "#8a4bd0", groundColor: "#1c0f38", intensity: 0.5 });
          ctx.light("point", { position: [-4.2, 1.2, -2.2], intensity: 22, distance: 18, color: "#2ee6ff" });

          // Grid floor
          ctx.plane({
            rotation: [-Math.PI / 2, 0, 0],
            width: 60,
            height: 60,
            position: [0, -2.9, 0],
            receiveShadow: true,
            wgsl: GRID_WGSL,
            uniforms: [snap, 0, 0, 0],
          });

          // Synthwave sun
          ctx.geometry(makeSunGeometry(), {
            key: "sun",
            position: [0, 2.35, -10],
            scale: 2.35,
            side: "double",
            wgsl: SUN_WGSL,
            uniforms: [avg, 0, 0, 0],
          });

          // Mountains
          ctx.cone({ position: [-4.4, -2.2, -8.0], scale: [2.4, 1.5, 1.1], color: "#1d0b38", emissive: "#170a2e", emissiveIntensity: 0.6, roughness: 1 });
          ctx.cone({ position: [3.7, -2.3, -9.2], scale: [2.8, 1.35, 1.0], color: "#1d0b38", emissive: "#170a2e", emissiveIntensity: 0.6, roughness: 1 });
          ctx.cone({ position: [-0.6, -2.35, -10.5], scale: [2.0, 1.1, 0.9], color: "#1d0b38", emissive: "#170a2e", emissiveIntensity: 0.6, roughness: 1 });

          // Statue group
          ctx.group({ position: [0, 0, 0] }, () => {
            ctx.cylinder({ radius: 0.55, height: 0.34, position: [0, -2.72, 0], color: "#c9c2b5", roughness: 0.42, metalness: 0.04, castShadow: true, receiveShadow: true });
            ctx.box({ width: 1.95, height: 0.45, depth: 0.72, position: [0, -2.28, 0], color: "#c4bcab", roughness: 0.42, metalness: 0.04, castShadow: true, receiveShadow: true });
            ctx.geometry(makeHeadGeometry(), {
              key: "head",
              color: "#c8c1b4",
              roughness: 0.40,
              metalness: 0.03,
              side: "double",
              castShadow: true,
              receiveShadow: true,
              wgsl: MARBLE_WGSL,
            });
            // Nose
            ctx.cone({ position: [0, -0.16, 0.72], rotation: [Math.PI / 2, 0, 0], scale: [0.22, 0.62, 0.36], color: "#c8c1b4", roughness: 0.42, metalness: 0.03, castShadow: true });
            // Brow ridge
            ctx.box({ width: 0.78, height: 0.09, depth: 0.14, position: [0, 0.30, 0.52], rotation: [0.12, 0, 0], color: "#c8c1b4", roughness: 0.42, metalness: 0.03, castShadow: true });
            // Eyes (neon)
            ctx.sphere({ radius: 0.05, position: [-0.23, 0.05, 0.66], emissive: "#00eaff", emissiveIntensity: 3.2, color: "#0a0a0a" });
            ctx.sphere({ radius: 0.05, position: [0.23, 0.05, 0.66], emissive: "#ff3ea5", emissiveIntensity: 3.2, color: "#0a0a0a" });
            // Chrome tiara
            ctx.torus({ radius: 0.74, tube: 0.06, position: [0, 0.62, 0], rotation: [Math.PI / 2, 0, 0], color: "#dfe3ee", metalness: 1.0, roughness: 0.12 });
            // Spinning neon halo
            ctx.torus({ key: "halo", radius: 1.45, tube: 0.06, position: [0, 0.32, -0.78], rotation: [0.12, 0, 0], emissive: "#ff3ea5", emissiveIntensity: 2.4 + avg * 3.2, color: "#14060c" });
          });
        }}
      />

      <div style={{ position: "absolute", top: 14, left: 18, display: "flex", flexDirection: "column", gap: 6 }}>
        <div style={{ color: "#57f7ff", fontFamily: "Georgia, serif", fontSize: 11, letterSpacing: 4, fontWeight: 700, textShadow: "0 1px 5px rgba(0,0,0,0.9)" }}>NEO-ARCHAIA</div>
        <div style={{ color: "#ffb066", fontFamily: "Georgia, serif", fontSize: 8, letterSpacing: 2.5, textShadow: "0 1px 5px rgba(0,0,0,0.9)" }}>SYNTHWAVE STATUE · 01</div>
      </div>

      <div style={{ position: "absolute", bottom: 14, left: 0, right: 0, display: "flex", flexDirection: "column", alignItems: "center", gap: 4, padding: "8px 14px", margin: "0 26px", borderRadius: 10, background: "rgba(8,4,20,0.55)" }}>
        <div style={{ color: "#ffffff", fontFamily: "Georgia, serif", fontSize: 30, fontWeight: 700, letterSpacing: 2, fontVariant: "tabular-nums", textShadow: "0 2px 8px rgba(0,0,0,0.9)" }}>{time.timeHms}</div>
        <div style={{ color: "#ff9bd4", fontFamily: "Georgia, serif", fontSize: 10, letterSpacing: 4, textShadow: "0 1px 6px rgba(0,0,0,0.9)" }}>{time.dateDisplay}</div>
        <div style={{ color: "#8be9ff", fontFamily: "Georgia, serif", fontSize: 10, letterSpacing: 1.5, fontVariant: "tabular-nums", textShadow: "0 1px 6px rgba(0,0,0,0.9)" }}>
          CPU {Math.round(cpu.usage || 0)}% · MEM {Math.round(mem.usagePercent || 0)}% · VRAM {Math.round((gpu.vramUsedMb || 0) / 1024)}GB
        </div>
      </div>

      <div
        onClick={() => mute()}
        style={{ position: "absolute", bottom: 130, right: 16, display: "flex", padding: "6px 12px", borderRadius: 4, background: "rgba(10,4,24,0.62)", borderWidth: 1, borderColor: "#ff3ea5", color: "#ff9bd4", fontFamily: "Georgia, serif", fontSize: 9, letterSpacing: 2, cursor: "pointer" }}
      >
        {vol.muted ? "SOUND · OFF" : "SOUND · ON"}
      </div>
    </div>
  );
}
