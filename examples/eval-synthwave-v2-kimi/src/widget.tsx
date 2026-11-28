const TAU = Math.PI * 2;

const MARBLE = {
  color: "#ddd7e8",
  roughness: 0.34,
  metalness: 0.08,
  wgsl: `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let n = fbm3(s.world_pos * 3.4, 4) * 0.5 + 0.5;
  let vein = abs(sin((s.world_pos.x * 0.8 + s.world_pos.y + s.world_pos.z * 0.35) * 13.0 + n * 7.0));
  let fine = smoothstep(0.035, 0.0, vein) * 0.16;
  let base = mix(vec3f(0.38, 0.33, 0.49), vec3f(0.76, 0.71, 0.84), n);
  o.albedo = mix(base, vec3f(0.20, 0.12, 0.32), fine);
  o.roughness = 0.36 + n * 0.15;
  o.normal = perturb_normal(s.normal, s.world_pos, n * 0.035, 0.025);
  return o;
}`,
};

const CHROME = { color: "#665070", metalness: 0.90, roughness: 0.31 };
const GOLD = { color: "#d9a45b", metalness: 0.68, roughness: 0.36, emissive: "#6b2c12", emissiveIntensity: 0.35 };
const NEON_CYAN = { color: "#64faff", emissive: "#19e9ff", emissiveIntensity: 4.2, roughness: 0.25 };
const NEON_PINK = { color: "#ff5ac8", emissive: "#ff149d", emissiveIntensity: 4.0, roughness: 0.25 };

function contour(y: number, rx: number, rz: number, zc = 0, segments = 48): Vec3[] {
  const out: Vec3[] = [];
  for (let i = 0; i < segments; i++) {
    const a = (i / segments) * TAU;
    const front = Math.max(0, Math.cos(a));
    out.push([rx * Math.sin(a), y, zc + rz * Math.cos(a) + front * front * 0.018]);
  }
  return out;
}

function buildHead(ctx: CanvasContext3D) {
  const rings = [
    contour(-0.50, 0.10, 0.19, 0.02),
    contour(-0.44, 0.28, 0.31, 0.025),
    contour(-0.29, 0.43, 0.39, 0.01),
    contour(-0.06, 0.55, 0.44, 0),
    contour(0.20, 0.62, 0.47, -0.01),
    contour(0.45, 0.64, 0.47, -0.025),
    contour(0.72, 0.62, 0.45, -0.04),
    contour(0.98, 0.55, 0.40, -0.055),
    contour(1.20, 0.41, 0.31, -0.065),
    contour(1.36, 0.20, 0.17, -0.06),
    contour(1.40, 0.025, 0.035, -0.055),
  ];
  ctx.loft(rings, { ...MARBLE, key: "marble-head", capBottom: true, capTop: true, castShadow: true });

  // Nose: a single loft gives the bridge, tip and nostrils a sculpted profile.
  const noseData = [
    [0.55, 0.055, 0.045, 0.45],
    [0.40, 0.068, 0.065, 0.51],
    [0.18, 0.074, 0.095, 0.59],
    [0.01, 0.105, 0.135, 0.65],
    [-0.08, 0.125, 0.085, 0.61],
    [-0.12, 0.075, 0.040, 0.52],
  ];
  ctx.loft(noseData.map((d) => contour(d[0], d[1], d[2], d[3], 28)), { ...MARBLE, capBottom: true, capTop: true, castShadow: true });

  for (const side of [-1, 1]) {
    ctx.sphere({ position: [side * 0.245, 0.325, 0.435], scale: [0.36, 0.17, 0.105], color: "#21162e", roughness: 0.72 });
    ctx.sphere({ position: [side * 0.245, 0.325, 0.477], scale: [0.245, 0.083, 0.055], color: "#c9c3d6", roughness: 0.4 });
    ctx.tube([
      [side * 0.09, 0.46, 0.46],
      [side * 0.20, 0.51, 0.49],
      [side * 0.34, 0.48, 0.46],
      [side * 0.43, 0.42, 0.39],
    ], 0.039, { ...MARBLE, radialSegments: 12, caps: true });
    ctx.tube([
      [side * 0.12, 0.34, 0.493],
      [side * 0.24, 0.385, 0.50],
      [side * 0.36, 0.335, 0.46],
    ], 0.018, { ...MARBLE, radialSegments: 10, caps: true });
    ctx.sphere({ position: [side * 0.615, 0.12, -0.015], scale: [0.16, 0.34, 0.19], ...MARBLE });
    ctx.torus({ position: [side * 0.66, 0.13, 0.005], rotation: [0, side * Math.PI / 2, 0], radius: 0.105, tube: 0.026, scale: [1, 1.32, 1], ...MARBLE });
  }

  // Mouth, philtrum and chin stay stone rather than painted.
  ctx.tube([[-0.20, -0.205, 0.405], [-0.10, -0.177, 0.455], [0, -0.20, 0.475], [0.10, -0.177, 0.455], [0.20, -0.205, 0.405]], 0.021, { color: "#6e456c", roughness: 0.55, radialSegments: 10, caps: true });
  ctx.tube([[-0.18, -0.22, 0.415], [0, -0.255, 0.46], [0.18, -0.22, 0.415]], 0.030, { ...MARBLE, radialSegments: 12, caps: true });
  ctx.tube([[0, -0.12, 0.49], [0, -0.16, 0.47]], 0.012, { color: "#8a769c", roughness: 0.5, caps: true });

  buildHair(ctx);
  buildLaurel(ctx);
  buildCybernetics(ctx);
}

function buildHair(ctx: CanvasContext3D) {
  ctx.sphere({ position: [0, 1.05, -0.06], scale: [1.18, 0.78, 0.90], color: "#25182f", metalness: 0.55, roughness: 0.38, segments: 48, castShadow: true });
  const curls: Instance3D[] = [];
  for (let row = 0; row < 5; row++) {
    const polar = 0.34 + row * 0.27;
    const count = 10 + row * 4;
    for (let i = 0; i < count; i++) {
      const az = (i / count) * TAU + row * 0.19;
      const rx = 0.61 * Math.sin(polar);
      curls.push({
        position: [rx * Math.sin(az), 0.66 + 0.82 * Math.cos(polar), -0.055 + 0.47 * Math.sin(polar) * Math.cos(az)],
        rotation: [0.10 * Math.sin(az), az, (i % 3 - 1) * 0.16],
        scale: 0.83 + ((i * 17 + row * 11) % 9) * 0.035,
        color: (i + row) % 5 === 0 ? "#c3a9d4" : ((i + row) % 3 === 0 ? "#806493" : "#4d365f"),
      });
    }
  }
  for (let row = 0; row < 3; row++) {
    const polar = 1.65 + row * 0.21;
    const count = 22;
    for (let i = 0; i < count; i++) {
      const az = (i / count) * TAU + row * 0.16;
      if (Math.cos(az) > 0.28) continue;
      const rx = 0.61 * Math.sin(polar);
      curls.push({
        position: [rx * Math.sin(az), 0.66 + 0.82 * Math.cos(polar), -0.055 + 0.47 * Math.sin(polar) * Math.cos(az)],
        rotation: [0.08 * Math.sin(az), az, (i % 3 - 1) * 0.19],
        scale: 0.82 + ((i * 7 + row * 13) % 8) * 0.035,
        color: (i + row) % 4 === 0 ? "#8a6a9c" : "#49324f",
      });
    }
  }
  ctx.instances("torus", curls, { ...CHROME, radius: 0.083, tube: 0.030, segments: 24, castShadow: true });

  // Torus curls alone keep the silhouette close to chiselled classical hair.
}

function buildLaurel(ctx: CanvasContext3D) {
  const leaf: Array<[number, number]> = [[0, -0.10], [0.048, -0.015], [0.038, 0.075], [0, 0.16], [-0.038, 0.075], [-0.048, -0.015]];
  for (const side of [-1, 1]) {
    const stem: Vec3[] = [];
    for (let i = 0; i < 6; i++) {
      const x = side * (0.26 + i * 0.060);
      const y = 1.03 - i * 0.075;
      const z = 0.50 - i * 0.035;
      stem.push([x, y - 0.025, z - 0.02]);
      ctx.extrude(leaf, 0.018, {
        ...GOLD,
        position: [x, y, z],
        rotation: [0.10, side * -0.12, side * (-0.85 + i * 0.06)],
        scale: [0.72, 0.78, 1],
      });
    }
    ctx.tube(stem, 0.012, { ...GOLD, radialSegments: 8, caps: true });
  }
}

function buildCybernetics(ctx: CanvasContext3D) {
  ctx.torus({ position: [-0.664, 0.25, -0.02], rotation: [0, -Math.PI / 2, 0], radius: 0.125, tube: 0.018, ...NEON_CYAN });
  ctx.torus({ position: [-0.67, 0.25, -0.02], rotation: [0, -Math.PI / 2, 0], radius: 0.075, tube: 0.012, ...CHROME });
  ctx.tube([[-0.66, 0.15, -0.04], [-0.61, -0.12, -0.02], [-0.43, -0.48, -0.08], [-0.32, -0.83, -0.12]], 0.026, { color: "#241b38", metalness: 0.85, roughness: 0.25, radialSegments: 10, caps: true });
  ctx.tube([[-0.665, 0.15, -0.012], [-0.615, -0.12, 0.008], [-0.435, -0.48, -0.052], [-0.325, -0.83, -0.092]], 0.007, { ...NEON_PINK, radialSegments: 8, caps: true });
  ctx.tube([[0.47, 0.11, 0.30], [0.38, -0.015, 0.39], [0.42, -0.13, 0.36], [0.31, -0.28, 0.38]], 0.009, { ...NEON_CYAN, radialSegments: 8, caps: true });
  ctx.sphere({ position: [0.47, 0.11, 0.30], radius: 0.026, ...NEON_CYAN });
}

function buildBust(ctx: CanvasContext3D) {
  const bust = [
    contour(-1.39, 0.70, 0.29, -0.10, 48),
    contour(-1.27, 0.82, 0.33, -0.09, 48),
    contour(-1.08, 0.69, 0.34, -0.08, 48),
    contour(-0.89, 0.46, 0.29, -0.07, 48),
    contour(-0.69, 0.29, 0.25, -0.055, 48),
    contour(-0.48, 0.27, 0.23, -0.045, 48),
  ];
  ctx.loft(bust, { ...MARBLE, capBottom: true, capTop: true, castShadow: true });
  for (const side of [-1, 1]) {
    ctx.tube([[side * 0.08, -0.77, 0.19], [side * 0.27, -0.96, 0.24], [side * 0.56, -1.12, 0.20]], 0.018, { color: "#aa9abb", roughness: 0.5, radialSegments: 10, caps: true });
  }
  ctx.lathe([[0.52, -1.74], [0.55, -1.70], [0.55, -1.65], [0.43, -1.62], [0.40, -1.53], [0.47, -1.48], [0.48, -1.41]], { color: "#211831", metalness: 0.78, roughness: 0.27, segments: 64, capBottom: true, capTop: true, castShadow: true });
  ctx.torus({ position: [0, -1.68, 0], rotation: [Math.PI / 2, 0, 0], radius: 0.535, tube: 0.012, ...NEON_PINK });
  ctx.torus({ position: [0, -1.46, 0], rotation: [Math.PI / 2, 0, 0], radius: 0.47, tube: 0.010, ...NEON_CYAN });
}

const BACKGROUND = `
  let uv = vec2f(in.uv.x, 1.0 - in.uv.y);
  let t = u.resolution_time.z;
  let aspect = u.resolution_time.w;
  var col = vec3f(0.012, 0.002, 0.035);
  var alpha = 0.30;

  let sunP = (uv - vec2f(0.50, 0.56)) * vec2f(aspect, 1.0);
  let sunD = length(sunP);
  let sun = 1.0 - smoothstep(0.274, 0.281, sunD);
  let stripe = smoothstep(0.12, 0.19, fract((uv.y + 0.012 * sin(t * 0.25)) * 25.0));
  let lowerCut = mix(stripe, 1.0, smoothstep(0.61, 0.72, uv.y));
  let sunGrad = mix(vec3f(1.65, 0.025, 0.48), vec3f(1.8, 0.65, 0.12), smoothstep(0.39, 0.94, uv.y));
  col += sunGrad * sun * lowerCut;
  alpha = max(alpha, sun * lowerCut * 0.92);
  let glow = (1.0 - smoothstep(0.24, 0.43, sunD)) * 0.20;
  col += vec3f(0.85, 0.015, 0.34) * glow;
  alpha = max(alpha, glow);

  if (uv.y < 0.35) {
    let depth = 0.35 - uv.y;
    let gx = abs(fract((uv.x - 0.5) / max(depth * 0.19, 0.008) + 0.5) - 0.5);
    let gy = abs(fract(0.055 / max(depth, 0.008) + t * 0.025) - 0.5);
    let grid = (1.0 - smoothstep(0.010, 0.033, min(gx, gy))) * smoothstep(0.0, 0.12, depth) * (1.0 - smoothstep(0.22, 0.35, depth));
    col += mix(vec3f(0.05, 0.65, 1.25), vec3f(1.2, 0.02, 0.62), uv.x) * grid;
    alpha = max(alpha, grid * 0.64);
    let horizon = 1.0 - smoothstep(0.001, 0.008, abs(uv.y - 0.35));
    col += vec3f(0.05, 0.75, 1.4) * horizon;
    alpha = max(alpha, horizon * 0.65);
  }

  let starCell = floor(uv * vec2f(76.0, 82.0));
  let starRnd = fract(sin(dot(starCell, vec2f(12.9898, 78.233))) * 43758.5453);
  let star = step(0.988, starRnd) * smoothstep(0.36, 0.58, uv.y) * (1.0 - sun);
  col += vec3f(0.40, 0.70, 1.0) * star * (0.45 + 0.35 * sin(t * 1.4 + starRnd * 30.0));
  alpha = max(alpha, star * 0.65);
  return vec4f(col, alpha);
`;

const SKY = `
fn sky(dir: vec3f) -> vec3f {
  let up = max(dir.y, 0.0);
  let cyan = pow(max(dir.x, 0.0), 3.0);
  let pink = pow(max(-dir.x, 0.0), 3.0);
  return vec3f(0.055, 0.035, 0.09) + vec3f(0.65, 0.78, 1.0) * up * 0.7 + vec3f(0.05, 0.65, 1.1) * cyan + vec3f(1.0, 0.04, 0.38) * pink;
}
`;

export default function SynthwaveHellas() {
  const time = useSource("system.time") || {};
  const cpu = useSource("system.cpu") || {};
  const audio = useSource("audio.volume") || {};
  const fft = useSource("audio.fft") || {};
  const playPause = useAction("play_pause");
  const next = useAction("next");
  const prev = useAction("prev");
  const mute = useAction("mute");
  const adjustVolume = useAction("volume_adjust");
  const bands = Array.from({ length: 16 }, (_, i) => Number(fft.bands?.[i] || 0));
  const energy = Math.min(1, Number(fft.rms || 0) * 2.5);
  const seconds = Number(time.unixMs || Date.now()) / 1000;
  const volume = Math.round(Number(audio.volume || 0));
  const cpuUsage = Math.round(Number(cpu.usage || 0));

  return (
    <div style={{ width: 440, height: 540, position: "relative", display: "flex", flexDirection: "column", overflow: "hidden" }}>
      <div style={{ position: "absolute", left: 0, bottom: 0, width: 440, height: 112, background: "linear-gradient(0deg,rgba(5,2,16,0.82),rgba(5,2,16,0))" }} />
      <canvas3d width={440} height={474} style={{ position: "absolute", left: 0, top: 0, width: 440, height: 474 }} draw={(ctx) => {
        ctx.camera([3.8, 0.55, 7.4], [0, -0.03, 0], { fov: 35 });
        ctx.clear(null);
        ctx.toneMapping("aces");
        ctx.exposure(0.96);
        ctx.environment({ wgsl: SKY, intensity: 0.86, background: false, rotation: 0.4 });
        ctx.shader(BACKGROUND, { time: seconds, audioBands: bands });
        ctx.ambient("#82719d", 0.18);
        ctx.light("directional", { position: [2.8, 4.5, 5], target: [0, 0.1, 0], color: "#e8e5ff", intensity: 2.25, castShadow: true, shadowRadius: 2 });
        ctx.light("point", { position: [-3.0, 0.9, 2.3], color: "#ff208f", intensity: 13, distance: 9 });
        ctx.light("point", { position: [3.2, 0.1, 2.0], color: "#25dfff", intensity: 12, distance: 9 });
        ctx.light("point", { position: [0, 2.8, -1.4], color: "#ff8b55", intensity: 10, distance: 7 });
        ctx.fog({ color: "#170821", near: 8.5, far: 15 });
        ctx.bloom({ threshold: 0.85, strength: 0.58 + energy * 0.25, radius: 0.65 });
        buildBust(ctx);
        ctx.group({ position: [0, -0.11, 0], rotation: [0, -0.10, 0] }, () => buildHead(ctx));
      }} />

      <div style={{ position: "absolute", left: 24, top: 20, width: 180, height: 40, display: "flex", flexDirection: "column" }}>
        <span style={{ width: 180, height: 19, color: "#f6d8ff", fontFamily: "Consolas, monospace", fontSize: 15, fontWeight: 700, letterSpacing: 3, textShadow: "0 0 10px rgba(255,35,174,0.85)" }}>HELLAS//84</span>
        <span style={{ width: 180, height: 13, color: "#70eaff", fontFamily: "Consolas, monospace", fontSize: 8, letterSpacing: 2, textShadow: "0 1px 4px #000" }}>SYNTHETIC ANTIQUITY</span>
      </div>

      <div onClick={() => mute({})} onWheel={(ev) => adjustVolume({ delta: (ev.delta || 0) < 0 ? 5 : -5 })} style={{ position: "absolute", right: 22, top: 20, width: 91, height: 40, display: "flex", flexDirection: "column", alignItems: "flex-end", cursor: "pointer" }}>
        <span style={{ width: 91, height: 19, color: audio.muted ? "#ff4b9b" : "#f6d8ff", fontFamily: "Consolas, monospace", fontSize: 15, textAlign: "right", fontVariant: "tabular-nums", textShadow: "0 1px 5px #000" }}>{audio.muted ? "MUTE" : `${volume}%`}</span>
        <span style={{ width: 91, height: 13, color: "#a990c1", fontFamily: "Consolas, monospace", fontSize: 8, letterSpacing: 2, textAlign: "right" }}>VOLUME ↕</span>
      </div>

      <div style={{ position: "absolute", left: 24, top: 448, width: 276, height: 69, display: "flex", flexDirection: "column" }}>
        <span style={{ width: 276, height: 51, color: "#fff2fb", fontFamily: "Consolas, monospace", fontSize: 43, fontWeight: 300, letterSpacing: 1, lineHeight: 1, fontVariant: "tabular-nums", textShadow: "0 0 14px rgba(255,40,172,0.48), 0 2px 4px #000" }}>{time.timeHm || "--:--"}</span>
        <span style={{ width: 276, height: 15, color: "#79e9ff", fontFamily: "Consolas, monospace", fontSize: 10, letterSpacing: 1.8, textShadow: "0 1px 4px #000" }}>{(time.dateDisplay || "AWAITING SIGNAL").toUpperCase()}</span>
      </div>

      <div style={{ position: "absolute", right: 22, top: 457, width: 104, height: 24, display: "flex", flexDirection: "row", justifyContent: "space-between" }}>
        {[["‹", prev], ["Ⅱ", playPause], ["›", next]].map(([label, action]) => (
          <div key={String(label)} onClick={() => action({})} style={{ width: 28, height: 24, display: "flex", alignItems: "center", justifyContent: "center", color: "#f9d6f1", fontFamily: "Consolas, monospace", fontSize: 18, borderWidth: 1, borderColor: "rgba(118,231,255,0.35)", borderRadius: 3, background: "rgba(17,7,30,0.40)", textShadow: "0 0 7px #ff3aad", _hover: { background: "rgba(255,45,166,0.24)", borderColor: "#ff55bd" } }}>
            <span style={{ width: 26, height: 22, textAlign: "center", fontSize: 17 }}>{String(label)}</span>
          </div>
        ))}
      </div>

      <div style={{ position: "absolute", right: 22, top: 491, width: 104, height: 19, display: "flex", flexDirection: "column" }}>
        <span style={{ width: 104, height: 12, color: "#aa91ba", fontFamily: "Consolas, monospace", fontSize: 8, letterSpacing: 1.2, textAlign: "right" }}>CPU {String(cpuUsage).padStart(2, "0")}%</span>
        <div style={{ width: 104, height: 3, marginTop: 4, background: "rgba(123,86,151,0.28)", borderRadius: 2 }}>
          <div style={{ width: Math.max(2, cpuUsage), height: 3, background: "linear-gradient(90deg,#27ddff,#ff3eaa)", borderRadius: 2 }} />
        </div>
      </div>
    </div>
  );
}
