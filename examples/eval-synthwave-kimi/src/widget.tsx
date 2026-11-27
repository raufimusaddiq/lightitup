const STATUE_WGSL = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let stoneNoise = fbm3(s.world_pos * 3.8, 3) * 0.5 + 0.5;
  let vein = pow(1.0 - abs(simplex3(s.world_pos * 5.2)), 10.0);
  let marble = mix(vec3f(0.34, 0.33, 0.40), vec3f(0.86, 0.82, 0.76), stoneNoise) + vein * 0.055;
  let cyber = smoothstep(0.12, 0.24, s.world_pos.x);
  o.albedo = mix(marble, vec3f(0.025, 0.035, 0.075), cyber);
  o.metalness = cyber * 0.92;
  o.roughness = mix(0.58, 0.22, cyber);
  o.normal = perturb_normal(normalize(s.normal), s.world_pos, stoneNoise, 0.022);
  let circuitX = smoothstep(0.465, 0.5, abs(fract(s.world_pos.x * 7.0 + s.world_pos.y * 2.0) - 0.5));
  let circuitY = smoothstep(0.475, 0.5, abs(fract(s.world_pos.y * 9.0) - 0.5));
  let scan = smoothstep(0.96, 1.0, sin(s.world_pos.y * 34.0 - s.time * 2.0) * 0.5 + 0.5);
  let energy = s.params[0].x;
  o.emissive = vec3f(0.0, 0.72, 1.0) * cyber * (max(circuitX * 0.45, circuitY) * (0.65 + energy) + scan * 0.12);
  return o;
}
`;

const SUN_WGSL = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let p = s.uv * 2.0 - 1.0;
  let disk = 1.0 - smoothstep(0.94, 1.0, length(p));
  let cuts = mix(0.08, 0.34, 1.0 - s.uv.y);
  let stripes = step(cuts, fract(s.uv.y * 15.0));
  let color = mix(vec3f(1.0, 0.025, 0.30), vec3f(1.0, 0.24, 0.035), s.uv.y);
  o.albedo = color * 0.22;
  o.emissive = color * (0.72 + s.params[0].x * 1.25);
  o.alpha = disk * stripes;
  o.roughness = 1.0;
  o.metalness = 0.0;
  return o;
}
`;

const GRID_WGSL = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let p = s.world_pos.xz * 1.45;
  let cell = abs(fract(p) - 0.5);
  let grid = max(smoothstep(0.455, 0.5, cell.x), smoothstep(0.455, 0.5, cell.y));
  let fade = 1.0 - smoothstep(1.4, 4.6, length(s.world_pos.xz));
  o.albedo = vec3f(0.08, 0.005, 0.12);
  o.emissive = vec3f(0.95, 0.008, 0.28) * grid * 0.82;
  o.alpha = grid * fade * 0.68;
  o.roughness = 0.8;
  return o;
}
`;

const SKY_WGSL = `
fn sky(dir: vec3f) -> vec3f {
  let horizon = pow(1.0 - abs(dir.y), 3.0);
  let cyan = pow(max(dot(dir, normalize(vec3f(1.0, 0.25, 1.0))), 0.0), 4.0);
  let pink = pow(max(dot(dir, normalize(vec3f(-1.0, 0.4, 0.7))), 0.0), 4.0);
  return vec3f(0.035, 0.022, 0.075) + horizon * vec3f(0.09, 0.012, 0.07)
    + cyan * vec3f(0.0, 0.28, 0.46) + pink * vec3f(0.42, 0.015, 0.12);
}
`;

function makeHeadGeometry() {
  const positions = [];
  const uvs = [];
  const indices = [];
  const rings = 36;
  const segments = 56;
  for (let i = 0; i <= rings; i++) {
    const v = i / rings;
    const theta = v * Math.PI;
    const rawY = Math.cos(theta) * 0.94;
    const y = rawY < 0 ? rawY * 0.84 : rawY;
    const sin = Math.sin(theta);
    const lower = Math.max(0, -y / 0.94);
    const width = 0.59 * (1 - lower * 0.12);
    for (let j = 0; j <= segments; j++) {
      const u = j / segments;
      const phi = u * Math.PI * 2;
      const front = Math.max(0, Math.cos(phi));
      const brow = Math.exp(-Math.pow((y - 0.28) / 0.18, 2)) * 0.035;
      const cheek = Math.exp(-Math.pow((y + 0.02) / 0.24, 2)) * 0.035;
      const chin = Math.exp(-Math.pow((y + 0.57) / 0.18, 2)) * 0.045;
      const x = width * sin * Math.sin(phi);
      let z = 0.485 * sin * Math.cos(phi);
      z += front * (brow + cheek + chin) * sin;
      if (Math.cos(phi) < 0) z *= 0.91;
      positions.push(x, y, z);
      uvs.push(u, v);
    }
  }
  for (let i = 0; i < rings; i++) {
    for (let j = 0; j < segments; j++) {
      const a = i * (segments + 1) + j;
      const b = a + segments + 1;
      indices.push(a, b, a + 1, b, b + 1, a + 1);
    }
  }
  return { positions, uvs, indices };
}

const HEAD_GEOMETRY = makeHeadGeometry();
const NOSE_GEOMETRY = {
  positions: [
    -0.085, 0.31, 0.47,  0.085, 0.31, 0.47,  0.0, 0.28, 0.565,
    -0.12, -0.09, 0.47,  0.12, -0.09, 0.47,  0.0, -0.075, 0.69,
    0.0, -0.16, 0.54,
  ],
  indices: [0, 2, 3, 2, 5, 3, 1, 4, 2, 2, 4, 5, 0, 1, 2, 3, 5, 6, 5, 4, 6, 3, 6, 4, 0, 3, 1, 1, 3, 4],
};

const CURLS = [];
const curlRows = [
  [0.30, 8, false], [0.58, 13, false], [0.84, 17, false],
  [1.08, 20, true], [1.30, 21, true], [1.48, 20, true],
];
for (let r = 0; r < curlRows.length; r++) {
  const [theta, count, skipFace] = curlRows[r];
  for (let j = 0; j < count; j++) {
    const phi = (j / count) * Math.PI * 2 + (r % 2) * 0.13;
    if (skipFace && Math.cos(phi) > (theta < 1.2 ? 0.60 : 0.12)) continue;
    const size = 0.18 + ((j * 7 + r * 3) % 5) * 0.012;
    CURLS.push({
      position: [
        0.565 * Math.sin(theta) * Math.sin(phi),
        0.94 * Math.cos(theta) + 0.035,
        0.49 * Math.sin(theta) * Math.cos(phi) - 0.025,
      ],
      scale: [size, size * 0.88, size],
      rotation: [phi * 0.3, phi, theta],
    });
  }
}

const FRAGMENTS = [
  { position: [0.78, 0.66, 0.10], scale: [0.12, 0.18, 0.08], rotation: [0.3, 0.4, 0.2] },
  { position: [0.91, 0.30, 0.04], scale: [0.08, 0.12, 0.07], rotation: [0.8, 0.2, 0.5] },
  { position: [0.76, -0.03, 0.14], scale: [0.10, 0.08, 0.12], rotation: [0.2, 0.9, 0.1] },
  { position: [0.98, -0.30, -0.02], scale: [0.06, 0.10, 0.06], rotation: [0.6, 0.1, 0.8] },
  { position: [0.66, -0.47, 0.12], scale: [0.07, 0.07, 0.11], rotation: [0.4, 0.7, 0.3] },
];

function Metric({ label, value, accent }) {
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
      <span style={{ color: "#aaa2c4", fontSize: 8, letterSpacing: 2, textShadow: "0 1px 3px #000" }}>{label}</span>
      <span style={{ color: accent, fontSize: 13, fontVariant: "tabular-nums", letterSpacing: 1, textShadow: "0 1px 4px #000" }}>{value}</span>
    </div>
  );
}

export default function Apollo86() {
  const time = useSource("system.time");
  const cpu = useSource("system.cpu");
  const memory = useSource("system.memory");
  const volume = useSource("audio.volume");
  const fft = useSource("audio.fft");
  const toggleMute = useAction("toggle_mute");
  const playPause = useAction("play_pause");
  const cpuUsage = Math.max(0, Math.min(100, Number(cpu?.usage || 0)));
  const memUsage = Math.max(0, Math.min(100, Number(memory?.usagePercent || 0)));
  const energy = Math.max(0, Math.min(1, Number(fft?.rms || 0)));
  const cores = (cpu?.cores || []).slice(0, 12);

  return (
    <div style={{ width: 420, height: 520, position: "relative", display: "flex", flexDirection: "column", background: "#080411", borderRadius: 24, overflow: "hidden" }}>
      <canvas3d
        width={420}
        height={520}
        style={{ position: "absolute", left: 0, top: 0 }}
        draw={(ctx) => {
          ctx.camera([0, 0.18, 5.5], [0, -0.02, 0], { fov: 36, near: 0.1, far: 40 });
          ctx.clear("#080411");
          ctx.toneMapping("neutral");
          ctx.exposure(0.82);
          ctx.environment({ wgsl: SKY_WGSL, intensity: 0.65 });
          ctx.ambient("#8b7bb5", 0.22);
          ctx.light("directional", { position: [-3, 5, 4], target: [0, 0, 0], color: "#fff1df", intensity: 1.65, castShadow: true, shadowMapSize: 2048, shadowRadius: 2 });
          ctx.light("point", { position: [-2.0, 0.8, 2.0], color: "#ff2088", intensity: 8, distance: 8 });
          ctx.light("point", { position: [2.0, 0.45, 1.8], color: "#20dfff", intensity: 11, distance: 8 });
          ctx.bloom({ threshold: 0.72, strength: 0.38 + energy * 0.30, radius: 0.58 });

          ctx.plane({ position: [0, 0.45, -1.35], width: 2.48, height: 2.48, wgsl: SUN_WGSL, uniforms: [energy], transparent: true, side: "double" });
          ctx.torus({ position: [0, 0.45, -1.31], radius: 1.26, tube: 0.009, color: "#ff4caa", emissive: "#ff1685", emissiveIntensity: 2.1, roughness: 0.3 });
          ctx.plane({ position: [0, -1.57, 0], rotation: [-Math.PI / 2, 0, 0], width: 9, height: 9, wgsl: GRID_WGSL, transparent: true, side: "double", receiveShadow: true });

          ctx.box({ position: [0, -1.48, 0], width: 1.20, height: 0.15, depth: 0.88, color: "#171326", metalness: 0.72, roughness: 0.28, castShadow: true, receiveShadow: true });
          ctx.box({ position: [0, -1.397, 0], width: 1.22, height: 0.018, depth: 0.90, color: "#ff258d", emissive: "#ff087e", emissiveIntensity: 2.2 });
          ctx.cylinder({ position: [0, -1.29, 0], radius: 0.44, height: 0.18, color: "#292238", metalness: 0.65, roughness: 0.34, castShadow: true });
          ctx.cylinder({ position: [0, -1.045, 0], radius: 0.32, height: 0.40, color: "#302a3e", metalness: 0.55, roughness: 0.40, castShadow: true, receiveShadow: true });
          for (let i = 0; i < 12; i++) {
            const a = (i / 12) * Math.PI * 2;
            ctx.cylinder({ position: [Math.sin(a) * 0.30, -1.045, Math.cos(a) * 0.30], radius: 0.025, height: 0.36, color: "#554a63", metalness: 0.55, roughness: 0.35, segments: 8 });
          }
          ctx.torus({ position: [0, -0.845, 0], rotation: [Math.PI / 2, 0, 0], radius: 0.36, tube: 0.014, color: "#59f3ff", emissive: "#00d9ff", emissiveIntensity: 2.3 });
          ctx.cylinder({ position: [0, -0.80, 0], radius: 0.29, height: 0.43, wgsl: STATUE_WGSL, uniforms: [energy], castShadow: true });

          ctx.group({ position: [0, 0.22, 0], rotation: [0.02, -0.20, -0.04] }, () => {
            ctx.geometry(HEAD_GEOMETRY, { key: "apollo-head", wgsl: STATUE_WGSL, uniforms: [energy], side: "double", castShadow: true, receiveShadow: true });
            ctx.geometry(NOSE_GEOMETRY, { wgsl: STATUE_WGSL, uniforms: [energy], side: "double", castShadow: true });
            ctx.instances("torus", CURLS, { wgsl: STATUE_WGSL, uniforms: [energy], tube: 0.16, segments: 16, castShadow: true });

            ctx.sphere({ position: [-0.53, 0.00, -0.01], scale: [0.13, 0.27, 0.12], wgsl: STATUE_WGSL, uniforms: [energy] });
            ctx.sphere({ position: [0.53, 0.00, -0.01], scale: [0.13, 0.27, 0.12], wgsl: STATUE_WGSL, uniforms: [energy] });
            ctx.torus({ position: [-0.565, 0.00, 0.00], rotation: [0, Math.PI / 2, 0], radius: 0.09, tube: 0.022, scale: [1, 1.4, 1], color: "#aaa3a2", roughness: 0.58 });
            ctx.torus({ position: [0.565, 0.00, 0.00], rotation: [0, Math.PI / 2, 0], radius: 0.09, tube: 0.022, scale: [1, 1.4, 1], color: "#133a4b", emissive: "#00cbea", emissiveIntensity: 0.8, metalness: 0.8 });

            ctx.sphere({ position: [-0.245, 0.17, 0.475], scale: [0.235, 0.065, 0.045], color: "#514653", roughness: 0.85 });
            ctx.sphere({ position: [0.245, 0.17, 0.475], scale: [0.235, 0.065, 0.045], color: "#142331", roughness: 0.85 });
            ctx.sphere({ position: [-0.245, 0.17, 0.510], scale: [0.120, 0.033, 0.022], color: "#b8b1a8", roughness: 0.52 });
            ctx.sphere({ position: [0.245, 0.17, 0.510], scale: [0.088, 0.030, 0.020], color: "#82f8ff", emissive: "#00ddff", emissiveIntensity: 1.65 });
            ctx.sphere({ position: [-0.245, 0.315, 0.455], scale: [0.29, 0.075, 0.085], rotation: [0, 0, -0.10], wgsl: STATUE_WGSL, uniforms: [energy] });
            ctx.sphere({ position: [0.245, 0.315, 0.455], scale: [0.29, 0.075, 0.085], rotation: [0, 0, 0.10], wgsl: STATUE_WGSL, uniforms: [energy] });

            ctx.sphere({ position: [0, -0.315, 0.515], scale: [0.25, 0.052, 0.065], color: "#9e7f88", roughness: 0.58 });
            ctx.box({ position: [0, -0.342, 0.558], width: 0.29, height: 0.014, depth: 0.018, color: "#3a2537", roughness: 0.8 });
            ctx.sphere({ position: [0, -0.375, 0.520], scale: [0.215, 0.055, 0.065], color: "#b99aa0", roughness: 0.55 });

            ctx.torus({ position: [0.555, 0.14, 0.02], rotation: [0, Math.PI / 2, 0], radius: 0.145, tube: 0.018, color: "#36eaff", emissive: "#00ccff", emissiveIntensity: 2.0, metalness: 0.7 });
          });

          ctx.instances("octahedron", FRAGMENTS, { color: "#45eaff", emissive: "#00b9e8", emissiveIntensity: 1.3, metalness: 0.88, roughness: 0.18 });
        }}
      />

      <div style={{ position: "absolute", left: 22, top: 18, display: "flex", flexDirection: "column", gap: 3 }}>
        <span style={{ color: "#6defff", fontSize: 8, letterSpacing: 2.6, textShadow: "0 1px 4px #000" }}>SYNTHETIC ANTIQUITY</span>
        <span style={{ color: "#fff4f8", fontSize: 24, fontWeight: 300, letterSpacing: 4.5, textShadow: "0 2px 8px #140016" }}>APOLLO//86</span>
      </div>
      <div style={{ position: "absolute", right: 20, top: 21, display: "flex", flexDirection: "column", alignItems: "flex-end", gap: 3 }}>
        <span style={{ color: "#ff74b9", fontSize: 15, fontVariant: "tabular-nums", letterSpacing: 1.5, textShadow: "0 1px 5px #000" }}>{time?.timeHm || "--:--"}</span>
        <span style={{ color: "#aaa2c4", fontSize: 8, letterSpacing: 1.4, textShadow: "0 1px 4px #000" }}>{time?.weekdayShort || "---"} / {time?.second || "--"} SEC</span>
      </div>

      <div style={{ position: "absolute", left: 20, right: 20, bottom: 17, display: "flex", flexDirection: "row", alignItems: "flex-end", justifyContent: "space-between" }}>
        <div style={{ display: "flex", flexDirection: "row", gap: 18, alignItems: "flex-end" }}>
          <Metric label="CPU" value={`${cpuUsage.toFixed(0)}%`} accent="#ff67b3" />
          <Metric label="MEM" value={`${memUsage.toFixed(0)}%`} accent="#6defff" />
          <canvas
            width={66}
            height={24}
            draw={(c) => {
              c.line(0, 23, 66, 23, { stroke: "#493550", width: 1 });
              c.bars(0, 2, 66, 20, cores.length ? cores : [cpuUsage], { fill: "#e43b96", gap: 2, radius: 1 });
            }}
          />
        </div>
        <div style={{ display: "flex", flexDirection: "row", gap: 12, alignItems: "center" }}>
          <span onClick={() => playPause()} style={{ color: "#c4bad5", fontSize: 8, letterSpacing: 1.2, textShadow: "0 1px 4px #000" }}>PLAY/PAUSE</span>
          <span onClick={() => toggleMute()} style={{ color: volume?.muted ? "#ff4f9e" : "#72efff", fontSize: 9, fontVariant: "tabular-nums", letterSpacing: 1, textShadow: "0 1px 4px #000" }}>
            {volume?.muted ? "MUTED" : `VOL ${Math.round(Number(volume?.volume || 0))}%`}
          </span>
        </div>
      </div>
    </div>
  );
}
