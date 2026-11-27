// Aurelia Armillary Chronometer — Cardless 3D Celestial Timepiece & Telemetry Orrery
// Built strictly from LightItUp SDK definitions.

const SKY_WGSL = `
fn sky(dir: vec3f) -> vec3f {
  let d = normalize(dir);

  // Smooth studio cyclorama gradient for rich, continuous metallic reflections
  let up = clamp(d.y * 0.5 + 0.5, 0.0, 1.0);
  var col = mix(vec3f(0.16, 0.12, 0.08), vec3f(0.08, 0.14, 0.24), up);

  // Broad warm champagne softbox (upper-front-right) — wraps silky specular ribbons across brass
  let key_dir = normalize(vec3f(0.55, 0.65, 0.52));
  let key_broad = pow(max(dot(d, key_dir), 0.0), 6.0);
  let key_spec = pow(max(dot(d, key_dir), 0.0), 28.0);
  col += vec3f(1.0, 0.90, 0.72) * (key_broad * 1.65 + key_spec * 4.2);

  // Cool sapphire studio strip (left-rim) — gives razor-clean cool metallic contrast
  let rim_dir = normalize(vec3f(-0.82, 0.24, 0.52));
  let rim_broad = pow(max(dot(d, rim_dir), 0.0), 7.0);
  let rim_spec = pow(max(dot(d, rim_dir), 0.0), 24.0);
  col += vec3f(0.45, 0.74, 1.0) * (rim_broad * 1.45 + rim_spec * 2.8);

  // Warm copper bounce from below-front so lower ring arcs glow warmly
  let bounce_dir = normalize(vec3f(0.10, -0.76, 0.64));
  let bounce = pow(max(dot(d, bounce_dir), 0.0), 3.5);
  col += vec3f(0.95, 0.58, 0.24) * bounce * 1.1;

  // Overhead zenith studio reflector band
  let zenith = pow(max(1.0 - abs(d.x * 1.25 - 0.12), 0.0), 10.0) * smoothstep(0.25, 0.85, d.y);
  col += vec3f(1.0, 0.96, 0.88) * zenith * 1.9;

  return col;
}
`;

// Silky lathe-turned horological satin brass (smooth, zero high-frequency glitter aliasing)
const BRASS_WGSL = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);

  // Gentle circumferential brushed satin sheen (smooth across pixels)
  let lathe = sin(s.uv.y * 6.2831853 * 5.0) * 0.5 + 0.5;
  let warm_var = fbm3(s.world_pos * 2.2, 2) * 0.5 + 0.5;

  // Crisp subtle engraved chapter markings along the ring face (low-slope smooth bands)
  let ticks_freq = max(s.params[0].x, 1.0);
  let tick_phase = abs(sin(s.uv.x * 3.14159265 * ticks_freq));
  let tick_mark = (1.0 - smoothstep(0.02, 0.11, tick_phase)) * s.params[0].y;
  let face_band = smoothstep(0.35, 0.75, abs(cos(s.uv.y * 6.2831853)));
  let engraving = tick_mark * face_band * 0.65;

  // Very subtle normal modulation so reflections remain silky and watch-grade
  let height = lathe * 0.18 + warm_var * 0.12 - engraving * 0.45;
  o.normal = perturb_normal(s.normal, s.world_pos, height, 0.028);

  // Satin champagne sheen vs darkened antique bronze in engraved grooves
  let tone = mix(0.90, 1.08, lathe * 0.6 + warm_var * 0.4);
  let groove_darken = mix(1.0, 0.48, engraving);
  o.albedo = o.albedo * tone * groove_darken;
  o.roughness = clamp(o.roughness + (1.0 - lathe) * 0.06 + engraving * 0.28, 0.14, 0.72);
  o.ao = o.ao * mix(1.0, 0.72, engraving);

  return o;
}
`;

// Mirror-satin heat-blued Swiss horological steel with sapphire Fresnel edge gleam
const BLUED_STEEL_WGSL = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);

  let satin = sin(s.uv.y * 6.2831853 * 4.0) * 0.5 + 0.5;
  let subtle_flow = fbm3(s.world_pos * 2.6, 2) * 0.5 + 0.5;

  o.normal = perturb_normal(s.normal, s.world_pos, satin * 0.15 + subtle_flow * 0.1, 0.022);

  let ndotv = max(dot(normalize(o.normal), normalize(s.view_dir)), 0.0);
  let fresnel = pow(1.0 - ndotv, 2.4);

  let midnight_steel = srgb_to_linear(vec3f(0.08, 0.16, 0.34));
  let royal_cobalt = srgb_to_linear(vec3f(0.24, 0.52, 0.92));
  o.albedo = mix(midnight_steel, royal_cobalt, fresnel * 0.72 + satin * 0.16);
  o.roughness = clamp(0.15 + (1.0 - satin) * 0.06, 0.12, 0.36);
  o.metalness = 0.95;

  // Delicate internal telemetry glow along the inner edge proportional to CPU load
  let cpu = clamp(s.params[0].x, 0.0, 1.0);
  let glow_col = mix(srgb_to_linear(vec3f(0.24, 0.72, 1.0)), srgb_to_linear(vec3f(1.0, 0.68, 0.24)), cpu);
  o.emissive = glow_col * fresnel * (0.18 + cpu * 0.65);

  return o;
}
`;

// Mirror-polished Obsidian & Deep Lapis Celestial Globe with clean, liquid-gold Kintsugi veins
const OBSIDIAN_CORE_WGSL = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);

  let p = normalize(s.world_pos);
  let spin = s.params[0].y;
  let rp_xz = rotate2(p.xz, spin);
  let sp = vec3f(rp_xz.x, p.y, rp_xz.y);

  // Smooth low-frequency organic flow (no harsh high-frequency grain)
  let warp = vec3f(
    fbm3(sp * 1.45 + vec3f(1.2, 0.0, 0.6), 2),
    fbm3(sp * 1.45 + vec3f(0.0, 1.8, -0.9), 2),
    fbm3(sp * 1.45 + vec3f(-1.4, 0.7, 1.3), 2)
  );
  let v = voronoi3(sp * 2.15 + warp * 0.32);
  let edge = v.y - v.x;

  // Bold, clean gilded Kintsugi fracture lines
  let vein_gold = 1.0 - smoothstep(0.022, 0.068, edge);
  let vein_molten = 1.0 - smoothstep(0.0, 0.026, edge);

  // Deep swirling lapis-lazuli clouding beneath glossy obsidian lacquer
  let nebula = fbm3(sp * 2.2 + warp * 0.55, 3) * 0.5 + 0.5;
  let nebula_smooth = smoothstep(0.28, 0.78, nebula);

  // Delicate celestial equator & tropic gold inlays
  let eq_line = 1.0 - smoothstep(0.012, 0.036, abs(sp.y));
  let tropic_line = 1.0 - smoothstep(0.008, 0.024, abs(abs(sp.y) - 0.40));
  let inlay = max(eq_line * 0.85, tropic_line * 0.45);

  // Only ultra-clean gentle relief along the inlaid veins — rest stays mirror-lacquered!
  let h = -vein_gold * 0.35 - inlay * 0.25;
  o.normal = perturb_normal(s.normal, s.world_pos, h, 0.035);

  let obsidian = srgb_to_linear(vec3f(0.022, 0.035, 0.075));
  let deep_lapis = srgb_to_linear(vec3f(0.075, 0.165, 0.36));
  let rich_gold = srgb_to_linear(vec3f(0.95, 0.74, 0.32));

  let metal_mask = clamp(max(vein_gold, inlay), 0.0, 1.0);
  var base_col = mix(obsidian, deep_lapis, nebula_smooth * 0.90);
  base_col = mix(base_col, rich_gold, metal_mask);

  // Smooth sapphire atmospheric rim sheen
  let ndotv = max(dot(normalize(o.normal), normalize(s.view_dir)), 0.0);
  let rim = pow(1.0 - ndotv, 2.8);

  o.albedo = base_col;
  o.metalness = mix(0.18, 0.96, metal_mask);
  o.roughness = mix(0.09, 0.19, nebula_smooth * (1.0 - metal_mask));

  // Warm golden glow strictly in the finest molten vein cores + faint sapphire rim
  let cpu_energy = 0.55 + clamp(s.params[0].x, 0.0, 1.0) * 1.45;
  let molten = srgb_to_linear(vec3f(1.0, 0.68, 0.20)) * vein_molten * (1.15 * cpu_energy);
  let rim_glow = srgb_to_linear(vec3f(0.22, 0.56, 1.0)) * rim * 0.32;
  o.emissive = molten + rim_glow;

  return o;
}
`;

// Sculpted 3D Dauphine horological watch hand (faceted diamond cross-section)
function createDauphineNeedle(length: number, tail: number, halfWidth: number, halfThickness: number) {
  const positions = [
    0, length, 0,
    0, -tail, 0,
    -halfWidth, 0, 0,
    halfWidth, 0, 0,
    0, 0, halfThickness,
    0, 0, -halfThickness,
  ];

  const indices = [
    0, 2, 4,
    0, 4, 3,
    1, 4, 2,
    1, 3, 4,
    0, 5, 2,
    0, 3, 5,
    1, 2, 5,
    1, 5, 3,
  ];

  const flatPos: number[] = [];
  const flatNorm: number[] = [];
  const flatIdx: number[] = [];

  for (let i = 0; i < indices.length; i += 3) {
    const i0 = indices[i] * 3;
    const i1 = indices[i + 1] * 3;
    const i2 = indices[i + 2] * 3;

    const ax = positions[i0], ay = positions[i0 + 1], az = positions[i0 + 2];
    const bx = positions[i1], by = positions[i1 + 1], bz = positions[i1 + 2];
    const cx = positions[i2], cy = positions[i2 + 1], cz = positions[i2 + 2];

    const ux = bx - ax, uy = by - ay, uz = bz - az;
    const vx = cx - ax, vy = cy - ay, vz = cz - az;
    let nx = uy * vz - uz * vy;
    let ny = uz * vx - ux * vz;
    let nz = ux * vy - uy * vx;
    const len = Math.hypot(nx, ny, nz) || 1;
    nx /= len; ny /= len; nz /= len;

    const base = flatPos.length / 3;
    flatPos.push(ax, ay, az, bx, by, bz, cx, cy, cz);
    flatNorm.push(nx, ny, nz, nx, ny, nz, nx, ny, nz);
    flatIdx.push(base, base + 1, base + 2);
  }

  return { positions: flatPos, normals: flatNorm, indices: flatIdx };
}

const MINUTE_NEEDLE_GEO = createDauphineNeedle(0.93, 0.22, 0.044, 0.022);
const HOUR_NEEDLE_GEO = createDauphineNeedle(0.64, 0.17, 0.056, 0.026);

// 4-pointed faceted compass finial crown for North & South poles
function createSpireFinial(height: number, radius: number) {
  const positions = [
    0, height, 0,
    0, -height * 0.35, 0,
    radius, 0, 0,
    0, 0, radius,
    -radius, 0, 0,
    0, 0, -radius,
  ];
  const indices = [
    0, 3, 2,
    0, 4, 3,
    0, 5, 4,
    0, 2, 5,
    1, 2, 3,
    1, 3, 4,
    1, 4, 5,
    1, 5, 2,
  ];
  const flatPos: number[] = [];
  const flatNorm: number[] = [];
  const flatIdx: number[] = [];
  for (let i = 0; i < indices.length; i += 3) {
    const i0 = indices[i] * 3;
    const i1 = indices[i + 1] * 3;
    const i2 = indices[i + 2] * 3;
    const ax = positions[i0], ay = positions[i0 + 1], az = positions[i0 + 2];
    const bx = positions[i1], by = positions[i1 + 1], bz = positions[i1 + 2];
    const cx = positions[i2], cy = positions[i2 + 1], cz = positions[i2 + 2];
    const ux = bx - ax, uy = by - ay, uz = bz - az;
    const vx = cx - ax, vy = cy - ay, vz = cz - az;
    let nx = uy * vz - uz * vy;
    let ny = uz * vx - ux * vz;
    let nz = ux * vy - uy * vx;
    const len = Math.hypot(nx, ny, nz) || 1;
    nx /= len; ny /= len; nz /= len;
    const base = flatPos.length / 3;
    flatPos.push(ax, ay, az, bx, by, bz, cx, cy, cz);
    flatNorm.push(nx, ny, nz, nx, ny, nz, nx, ny, nz);
    flatIdx.push(base, base + 1, base + 2);
  }
  return { positions: flatPos, normals: flatNorm, indices: flatIdx };
}

const FINIAL_GEO = createSpireFinial(0.24, 0.075);

export default function AureliaArmillary() {
  const time = useSource("system.time");
  const cpu = useSource("system.cpu");
  const memory = useSource("system.memory");
  const [viewMode, setViewMode] = useState<"equatorial" | "gimbal">("equatorial");

  const hourNum = Number(time?.hour ?? 10);
  const minuteNum = Number(time?.minute ?? 10);
  const secondNum = Number(time?.second ?? 30);
  const msFrac = ((time?.unixMs ?? 0) % 1000) / 1000;
  const smoothSec = secondNum + msFrac;
  const smoothMin = minuteNum + smoothSec / 60;
  const smoothHour = (hourNum % 12) + smoothMin / 60;

  const cpuUsage = Math.max(0, Math.min(100, Number(cpu?.usage ?? 18)));
  const cpuNorm = cpuUsage / 100;
  const cores: number[] = Array.isArray(cpu?.cores) && cpu.cores.length > 0
    ? cpu.cores
    : [18, 32, 24, 14, 28, 22, 12, 16];
  const coreCount = cpu?.coreCount ?? cores.length;

  const memPercent = Math.max(0, Math.min(100, Number(memory?.usagePercent ?? 54)));
  const memNorm = memPercent / 100;
  const memUsedGb = Number(memory?.usedGb ?? 16.0);
  const memTotalGb = Number(memory?.totalGb ?? 32.0);

  // Clockwise angles in XY plane (0 = 12 o'clock / +Y, clockwise = negative Z rotation)
  const hourAngle = -(smoothHour / 12) * Math.PI * 2;
  const minuteAngle = -(smoothMin / 60) * Math.PI * 2;
  const secondAngle = -(smoothSec / 60) * Math.PI * 2;

  const timeHm = time?.timeHm ?? `${String(hourNum).padStart(2, "0")}:${String(minuteNum).padStart(2, "0")}`;
  const secStr = String(secondNum).padStart(2, "0");
  const dateDisplay = (time?.dateDisplay ?? "SAT · NOV 28").toUpperCase();

  return (
    <div
      style={{
        width: 320,
        height: 416,
        position: "relative",
        display: "flex",
        flexDirection: "column",
        alignItems: "center",
        justifyContent: "flex-end",
      }}
      onClick={() => setViewMode((m) => (m === "equatorial" ? "gimbal" : "equatorial"))}
    >
      <canvas3d
        width={320}
        height={416}
        draw={(ctx) => {
          // Transparent desktop background
          ctx.clear(null);

          // Camera positioned so the armillary floats cleanly in the upper 76% with airy margin
          const camPos: [number, number, number] =
            viewMode === "equatorial" ? [0.62, 0.52, 6.18] : [2.15, 1.35, 5.65];
          ctx.camera(camPos, [0, -0.35, 0], { fov: 35, near: 0.1, far: 30 });

          // Custom studio HDRI reflections (background remains transparent)
          ctx.environment({ wgsl: SKY_WGSL, intensity: 1.2, rotationDeg: 22 });

          // Physical studio lighting + soft self-shadowing across interlocking brass gimbals
          ctx.light("directional", {
            position: [3.2, 4.6, 4.0],
            target: [0, 0, 0],
            color: "#fff1d8",
            intensity: 3.1,
            castShadow: true,
            shadowRadius: 2.5,
            shadowBias: -0.0006,
            shadowNormalBias: 0.015,
            shadowMapSize: 2048,
          });
          ctx.light("directional", {
            position: [-4.2, 1.8, 2.4],
            target: [0, 0, 0],
            color: "#7eb8ff",
            intensity: 1.4,
          });
          ctx.light("hemisphere", {
            color: "#cce0ff",
            groundColor: "#4f361e",
            intensity: 0.45,
          });
          // Internal molten core light casting warm glow onto the inner faces of the brass & blued-steel rings
          ctx.light("point", {
            position: [0, 0, 0.14],
            color: "#ffaa42",
            intensity: 3.6 + cpuNorm * 2.8,
            distance: 2.7,
            decay: 2,
          });

          ctx.toneMapping("aces");
          ctx.exposure(1.06);
          ctx.bloom({ threshold: 1.15, strength: 0.30, radius: 0.45 });

          // Subtle breathing elevation & slow celestial precession
          const bobY = Math.sin(smoothSec * 0.25) * 0.022;
          const precession = (smoothMin * 0.03) + (smoothSec * 0.003);

          ctx.group({ position: [0, 0.12 + bobY, 0], rotation: [0.05, -0.10, 0] }, () => {
            // === 1. OUTER MERIDIAN BEZEL RING (Silky Satin Antique Gold) ===
            ctx.torus({
              key: "outer_meridian",
              radius: 1.13,
              tube: 0.044,
              segments: 96,
              color: "#d9ab58",
              metalness: 0.94,
              roughness: 0.22,
              wgsl: BRASS_WGSL,
              uniforms: [60.0, 0.85],
              castShadow: true,
              receiveShadow: true,
            });

            // Inner chamfered champagne gold chapter bezel
            ctx.torus({
              radius: 1.068,
              tube: 0.014,
              segments: 96,
              color: "#f5d792",
              metalness: 0.96,
              roughness: 0.14,
              receiveShadow: true,
            });

            // Subtle outer bronze filigree rim behind the main bezel for sculptural depth
            ctx.torus({
              position: [0, 0, -0.035],
              radius: 1.15,
              tube: 0.016,
              segments: 96,
              color: "#8e662f",
              metalness: 0.90,
              roughness: 0.28,
            });

            // === 2. 60 PRECISION HOROLOGICAL CHAPTER TICKS (Instanced) ===
            const minorTicks = [];
            const majorTicks = [];
            for (let i = 0; i < 60; i++) {
              const a = (i / 60) * Math.PI * 2;
              const isMajor = i % 5 === 0;
              const r = isMajor ? 1.008 : 1.032;
              const x = Math.sin(a) * r;
              const y = Math.cos(a) * r;
              const entry = {
                position: [x, y, 0.018] as [number, number, number],
                rotation: [0, 0, -a] as [number, number, number],
                scale: isMajor
                  ? ([0.024, 0.098, 0.022] as [number, number, number])
                  : ([0.010, 0.044, 0.012] as [number, number, number]),
                color: i % 15 === 0 ? "#fff2cc" : isMajor ? "#ebc477" : "#a37e42",
              };
              if (isMajor) majorTicks.push(entry);
              else minorTicks.push(entry);
            }
            ctx.instances("box", minorTicks, {
              metalness: 0.92,
              roughness: 0.24,
              castShadow: true,
            });
            ctx.instances("box", majorTicks, {
              metalness: 0.96,
              roughness: 0.14,
              castShadow: true,
            });

            // === 3. ARCHITECTURAL POLE CROWN, PLUMB FINIAL & CARDINAL TRUNNIONS ===
            // North crown suspension assembly
            ctx.group({ position: [0, 1.17, 0] }, () => {
              ctx.cylinder({
                radius: 0.056,
                height: 0.11,
                segments: 32,
                color: "#ce9c49",
                metalness: 0.94,
                roughness: 0.20,
                castShadow: true,
              });
              ctx.torus({
                position: [0, 0.058, 0],
                rotation: [Math.PI / 2, 0, 0],
                radius: 0.068,
                tube: 0.014,
                color: "#f6d894",
                metalness: 0.96,
                roughness: 0.14,
              });
              ctx.torus({
                position: [0, 0.165, 0],
                radius: 0.072,
                tube: 0.016,
                color: "#e2b867",
                metalness: 0.95,
                roughness: 0.17,
                castShadow: true,
              });
              ctx.geometry(FINIAL_GEO, {
                position: [0, 0.06, 0],
                scale: [0.58, 0.58, 0.58],
                color: "#fae0a4",
                metalness: 0.96,
                roughness: 0.13,
              });
            });

            // South plumb finial assembly
            ctx.group({ position: [0, -1.17, 0], rotation: [Math.PI, 0, 0] }, () => {
              ctx.cylinder({
                radius: 0.048,
                height: 0.09,
                segments: 32,
                color: "#ce9c49",
                metalness: 0.94,
                roughness: 0.22,
                castShadow: true,
              });
              ctx.geometry(FINIAL_GEO, {
                position: [0, 0.05, 0],
                scale: [0.85, 0.85, 0.85],
                color: "#ecc577",
                metalness: 0.95,
                roughness: 0.16,
                castShadow: true,
              });
            });

            // East & West pivot trunnion caps
            for (const sx of [-1, 1]) {
              ctx.group({ position: [sx * 1.14, 0, 0], rotation: [0, 0, -sx * Math.PI / 2] }, () => {
                ctx.cylinder({
                  radius: 0.044,
                  height: 0.11,
                  segments: 24,
                  color: "#ce9c4a",
                  metalness: 0.94,
                  roughness: 0.20,
                });
                ctx.sphere({
                  position: [0, 0.065, 0],
                  radius: 0.036,
                  color: "#f5d792",
                  metalness: 0.96,
                  roughness: 0.13,
                });
              });
            }

            // === 4. TILTED ECLIPTIC GIMBAL RING (3D Perspective Band) + CPU CORE CONSTELLATION ===
            // Minimum projected semi-axis ~0.71 > core (0.365) & memory halo (0.54) so the clock face stays unobstructed
            ctx.group({ rotation: [0.58, -0.36 + precession * 0.22, 0.30] }, () => {
              ctx.torus({
                key: "ecliptic_ring",
                radius: 0.91,
                tube: 0.027,
                segments: 96,
                color: "#cfa04d",
                metalness: 0.93,
                roughness: 0.20,
                wgsl: BRASS_WGSL,
                uniforms: [36.0, 0.7],
                castShadow: true,
                receiveShadow: true,
              });

              // Per-core CPU telemetry crystal jewels seated around the ecliptic ring
              const nCores = Math.min(cores.length, 24);
              const bezelInstances = [];
              const coolGemInstances = [];
              const warmGemInstances = [];
              for (let i = 0; i < nCores; i++) {
                const a = (i / nCores) * Math.PI * 2;
                const load = Math.max(0, Math.min(1, Number(cores[i] ?? 15) / 100));
                const rBase = 0.91;
                const ext = 0.036 + load * 0.088;
                const cx = Math.cos(a) * (rBase + ext * 0.45);
                const cy = Math.sin(a) * (rBase + ext * 0.45);
                bezelInstances.push({
                  position: [cx, cy, 0] as [number, number, number],
                  rotation: [0, 0, a - Math.PI / 2] as [number, number, number],
                  scale: [0.025, ext, 0.025] as [number, number, number],
                  color: "#dfb668",
                });
                const gx = Math.cos(a) * (rBase + ext + 0.022);
                const gy = Math.sin(a) * (rBase + ext + 0.022);
                const gemEntry = {
                  position: [gx, gy, 0] as [number, number, number],
                  rotation: [0.45, a, a] as [number, number, number],
                  scale: 0.040 + load * 0.026,
                  color: load >= 0.45 ? "#ffb44d" : "#66ceff",
                };
                if (load >= 0.45) warmGemInstances.push(gemEntry);
                else coolGemInstances.push(gemEntry);
              }
              ctx.instances("cylinder", bezelInstances, {
                metalness: 0.94,
                roughness: 0.20,
              });
              if (coolGemInstances.length > 0) {
                ctx.instances("octahedron", coolGemInstances, {
                  color: "#ffffff",
                  emissive: "#38b4ff",
                  emissiveIntensity: 1.45,
                  metalness: 0.2,
                  roughness: 0.12,
                });
              }
              if (warmGemInstances.length > 0) {
                ctx.instances("octahedron", warmGemInstances, {
                  color: "#ffffff",
                  emissive: "#ff8c24",
                  emissiveIntensity: 1.85,
                  metalness: 0.2,
                  roughness: 0.12,
                });
              }
            });

            // === 5. INNER BLUED-STEEL EQUATORIAL GIMBAL (Frames core & memory halo cleanly in 3D) ===
            // Projected minor semi-axis ~0.55 > core (0.365) so it crowns the obsidian core without bisecting the hands
            ctx.group({ rotation: [0.58 + cpuNorm * 0.12, 0.44 - precession * 0.30, -0.44] }, () => {
              ctx.torus({
                key: "blued_gimbal",
                radius: 0.74,
                tube: 0.026,
                segments: 84,
                color: "#294b7a",
                metalness: 0.95,
                roughness: 0.16,
                wgsl: BLUED_STEEL_WGSL,
                uniforms: [cpuNorm],
                castShadow: true,
                receiveShadow: true,
              });

              // Fine rose-gold trim pinions on the blued-steel equator
              for (const s of [-1, 1]) {
                ctx.sphere({
                  position: [s * 0.74, 0, 0],
                  radius: 0.036,
                  color: "#eba67a",
                  metalness: 0.96,
                  roughness: 0.14,
                });
              }
            });

            // Secondary subtle antique-bronze horizon colure ring (counter-tilted for rich armillary depth)
            ctx.group({ rotation: [-0.60, 0.44, 0.20] }, () => {
              ctx.torus({
                radius: 0.83,
                tube: 0.015,
                segments: 84,
                color: "#9d7236",
                metalness: 0.92,
                roughness: 0.24,
                castShadow: true,
              });
            });

            // === 6. MEMORY EQUATORIAL CRYSTAL HALO (24 Segmented Facets on Dark Titanium Track) ===
            ctx.torus({
              position: [0, 0, 0.025],
              radius: 0.54,
              tube: 0.009,
              segments: 72,
              color: "#1b2436",
              metalness: 0.86,
              roughness: 0.32,
            });

            const memSegments = 24;
            const litCount = Math.round(memNorm * memSegments);
            const litCrystals = [];
            const dimCrystals = [];
            for (let i = 0; i < memSegments; i++) {
              const a = (i / memSegments) * Math.PI * 2;
              const r = 0.54;
              const x = Math.sin(a) * r;
              const y = Math.cos(a) * r;
              const inst = {
                position: [x, y, 0.042] as [number, number, number],
                rotation: [0, 0, -a] as [number, number, number],
                scale: [0.026, 0.056, 0.020] as [number, number, number],
              };
              if (i < litCount) {
                litCrystals.push({
                  ...inst,
                  color: i > memSegments * 0.8 ? "#ff8842" : "#ffce6b",
                });
              } else {
                dimCrystals.push({
                  ...inst,
                  color: "#222e44",
                });
              }
            }
            if (litCrystals.length > 0) {
              ctx.instances("box", litCrystals, {
                color: "#ffffff",
                emissive: "#ffb342",
                emissiveIntensity: 1.75,
                metalness: 0.35,
                roughness: 0.16,
              });
            }
            if (dimCrystals.length > 0) {
              ctx.instances("box", dimCrystals, {
                color: "#ffffff",
                metalness: 0.72,
                roughness: 0.34,
              });
            }

            // === 7. CENTRAL OBSIDIAN & LIQUID-GOLD CELESTIAL CORE ===
            ctx.sphere({
              key: "obsidian_core",
              radius: 0.365,
              segments: 72,
              color: "#0f172a",
              metalness: 0.25,
              roughness: 0.12,
              wgsl: OBSIDIAN_CORE_WGSL,
              uniforms: [cpuNorm, precession * 0.9],
              castShadow: true,
              receiveShadow: true,
            });

            // Delicate polished gold equatorial collar hugging the obsidian sphere
            ctx.torus({
              radius: 0.382,
              tube: 0.011,
              segments: 72,
              rotation: [Math.PI / 2 - 0.32, 0.20, 0],
              color: "#f5d488",
              metalness: 0.97,
              roughness: 0.12,
            });

            // === 8. SCULPTED DAUPHINE CLOCK HANDS & LIVE SECOND COMET ===
            // Central stepped pinion boss projecting cleanly in front of the core
            ctx.cylinder({
              position: [0, 0, 0.39],
              rotation: [Math.PI / 2, 0, 0],
              radius: 0.062,
              height: 0.08,
              segments: 32,
              color: "#24344e",
              metalness: 0.92,
              roughness: 0.22,
              castShadow: true,
            });
            ctx.cylinder({
              position: [0, 0, 0.415],
              rotation: [Math.PI / 2, 0, 0],
              radius: 0.048,
              height: 0.07,
              segments: 32,
              color: "#ecc472",
              metalness: 0.96,
              roughness: 0.14,
              castShadow: true,
            });
            ctx.sphere({
              position: [0, 0, 0.455],
              radius: 0.032,
              color: "#fff4d6",
              emissive: "#ffc158",
              emissiveIntensity: 0.95,
              metalness: 0.9,
              roughness: 0.12,
            });

            // Hour Dauphine hand (warm polished rose-gold)
            ctx.group({ position: [0, 0, 0.405], rotation: [0, 0, hourAngle] }, () => {
              ctx.geometry(HOUR_NEEDLE_GEO, {
                key: "hour_hand",
                color: "#eba876",
                metalness: 0.96,
                roughness: 0.15,
                castShadow: true,
              });
            });

            // Minute Dauphine hand (luminous champagne gold)
            ctx.group({ position: [0, 0, 0.432], rotation: [0, 0, minuteAngle] }, () => {
              ctx.geometry(MINUTE_NEEDLE_GEO, {
                key: "minute_hand",
                color: "#fae1a2",
                metalness: 0.97,
                roughness: 0.12,
                castShadow: true,
              });
            });

            // Live second-hand luminous comet + 8 trailing amber-gold pearls on the outer chapter track
            const secOrbitR = 1.005;
            const secX = -Math.sin(secondAngle) * secOrbitR;
            const secY = Math.cos(secondAngle) * secOrbitR;
            ctx.group({ position: [secX, secY, 0.068] }, () => {
              ctx.sphere({
                key: "second_comet",
                radius: 0.038,
                color: "#fff8e8",
                emissive: "#ffc95c",
                emissiveIntensity: 2.5,
                roughness: 0.1,
              });
              ctx.torus({
                radius: 0.056,
                tube: 0.008,
                segments: 32,
                color: "#f2cc7c",
                metalness: 0.96,
                roughness: 0.14,
              });
            });

            const trailPearls = [];
            for (let t = 1; t <= 8; t++) {
              const ta = secondAngle + t * 0.056;
              const fade = 1 - t / 9;
              trailPearls.push({
                position: [-Math.sin(ta) * secOrbitR, Math.cos(ta) * secOrbitR, 0.068] as [number, number, number],
                scale: 0.044 * fade,
                color: "#ffbe4f",
              });
            }
            ctx.instances("sphere", trailPearls, {
              color: "#ffffff",
              emissive: "#ff9e2e",
              emissiveIntensity: 1.65,
              roughness: 0.14,
            });
          });
        }}
      />

      {/* Frameless Museum-Placard Typography floating directly over the desktop wallpaper */}
      <div
        style={{
          position: "absolute",
          bottom: 10,
          left: 0,
          right: 0,
          display: "flex",
          flexDirection: "column",
          alignItems: "center",
          gap: 3,
        }}
      >
        {/* Main Time Readout */}
        <div
          style={{
            display: "flex",
            flexDirection: "row",
            alignItems: "flex-end",
            justifyContent: "center",
            gap: 4,
          }}
        >
          <span
            style={{
              color: "#faf4e8",
              fontSize: 36,
              fontWeight: 500,
              letterSpacing: 3.0,
              fontVariant: "tabular-nums",
              lineHeight: 1.0,
              textShadow: "0 2px 7px rgba(0, 0, 0, 0.78)",
            }}
          >
            {timeHm}
          </span>
          <span
            style={{
              color: "#ecc476",
              fontSize: 15,
              fontWeight: 600,
              letterSpacing: 1.0,
              fontVariant: "tabular-nums",
              paddingBottom: 4,
              textShadow: "0 1px 5px rgba(0, 0, 0, 0.82)",
            }}
          >
            :{secStr}
          </span>
        </div>

        {/* Date & Gold Hairline */}
        <div
          style={{
            display: "flex",
            flexDirection: "row",
            alignItems: "center",
            gap: 8,
          }}
        >
          <div
            style={{
              width: 20,
              height: 1,
              background: "linear-gradient(90deg, rgba(236,196,118,0.0), rgba(236,196,118,0.88))",
            }}
          />
          <span
            style={{
              color: "#ecd090",
              fontSize: 10.5,
              fontWeight: 600,
              letterSpacing: 2.6,
              textShadow: "0 1px 5px rgba(0, 0, 0, 0.84)",
            }}
          >
            {dateDisplay}
          </span>
          <div
            style={{
              width: 20,
              height: 1,
              background: "linear-gradient(90deg, rgba(236,196,118,0.88), rgba(236,196,118,0.0))",
            }}
          />
        </div>

        {/* Minimalist Telemetry Line */}
        <div
          style={{
            display: "flex",
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "center",
            gap: 10,
            marginTop: 2,
          }}
        >
          <div style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 4 }}>
            <div
              style={{
                width: 5,
                height: 5,
                borderRadius: 3,
                background: cpuNorm > 0.65 ? "#ff9b3d" : "#62c8ff",
                boxShadow: cpuNorm > 0.65 ? "0 0 6px rgba(255,155,61,0.9)" : "0 0 6px rgba(98,200,255,0.9)",
              }}
            />
            <span
              style={{
                color: "#e6eef8",
                fontSize: 10.5,
                fontWeight: 500,
                letterSpacing: 1.0,
                fontVariant: "tabular-nums",
                textShadow: "0 1px 4px rgba(0, 0, 0, 0.84)",
              }}
            >
              CPU {Math.round(cpuUsage)}% · {coreCount}C
            </span>
          </div>

          <span
            style={{
              color: "rgba(236, 196, 118, 0.75)",
              fontSize: 9,
              textShadow: "0 1px 4px rgba(0, 0, 0, 0.82)",
            }}
          >
            ◆
          </span>

          <div style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 4 }}>
            <div
              style={{
                width: 5,
                height: 5,
                borderRadius: 3,
                background: "#ffce6b",
                boxShadow: "0 0 6px rgba(255,206,107,0.9)",
              }}
            />
            <span
              style={{
                color: "#e6eef8",
                fontSize: 10.5,
                fontWeight: 500,
                letterSpacing: 1.0,
                fontVariant: "tabular-nums",
                textShadow: "0 1px 4px rgba(0, 0, 0, 0.84)",
              }}
            >
              MEM {Math.round(memPercent)}% ({memUsedGb.toFixed(0)}/{memTotalGb.toFixed(0)}G)
            </span>
          </div>
        </div>
      </div>
    </div>
  );
}
