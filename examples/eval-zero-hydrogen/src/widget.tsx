import type {
  CanvasContext3D,
  CpuSourceData,
  Geometry3D,
  Instance3D,
  MemorySourceData,
  TimeSourceData,
  Vec3,
} from "lightitup";

interface VolumeSourceData {
  muted: boolean;
  scalar: number;
  volume: number;
}

const W = 360;
const H = 460;

// Procedural studio-observatory HDR environment for silky metallic reflections
const SKY_WGSL = /* wgsl */ `
fn sky(dir: vec3f) -> vec3f {
  let d = normalize(dir);
  let horizon = exp(-abs(d.y) * 4.5);
  let zenith = clamp(d.y * 0.5 + 0.5, 0.0, 1.0);

  let base_cool = vec3f(0.08, 0.14, 0.24) * (0.4 + 0.6 * zenith);
  let horizon_glow = vec3f(0.52, 0.40, 0.30) * horizon;

  // Warm key softbox (upper-right-front)
  let key_dir = normalize(vec3f(0.55, 0.72, 0.42));
  let key_spot = pow(max(dot(d, key_dir), 0.0), 12.0);
  let key_core = smoothstep(0.86, 0.96, dot(d, key_dir));
  let key_light = vec3f(3.4, 3.0, 2.45) * (key_spot * 0.6 + key_core * 1.1);

  // Cool cyan rim softbox (left-back)
  let rim_dir = normalize(vec3f(-0.72, 0.36, -0.58));
  let rim_spot = pow(max(dot(d, rim_dir), 0.0), 9.0);
  let rim_core = smoothstep(0.82, 0.95, dot(d, rim_dir));
  let rim_light = vec3f(0.9, 2.05, 3.25) * (rim_spot * 0.65 + rim_core * 0.95);

  // Warm ground bounce card so downward-facing bevels read clearly
  let bounce_dir = normalize(vec3f(0.12, -0.85, 0.48));
  let bounce = pow(max(dot(d, bounce_dir), 0.0), 2.5) * vec3f(0.42, 0.31, 0.22);

  return base_cool + horizon_glow + key_light + rim_light + bounce;
}
`;

// Smooth satin-brushed metal with clean machined graduations (no aliasing speckle)
const WGSL_BRUSHED_METAL = /* wgsl */ `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let brush_freq = s.params[0].x;
  let tick_count = s.params[0].y;
  let bump_amp = s.params[0].z;

  let r = length(s.world_pos.xy);
  let soft_grain = fbm3(s.world_pos * 5.5, 2);
  let lathe = sin(r * brush_freq + soft_grain * 0.9);
  let micro_h = lathe * 0.5 + soft_grain * 0.5;

  o.normal = perturb_normal(s.normal, s.world_pos, micro_h, bump_amp);
  o.roughness = clamp(o.roughness + soft_grain * 0.028 + lathe * 0.012, 0.12, 0.85);

  if (tick_count > 0.5) {
    let ang = atan2(s.world_pos.y, s.world_pos.x);
    let sector = abs(sin(ang * tick_count * 0.5));
    let groove = 1.0 - smoothstep(0.0, 0.04, sector);
    o.albedo = mix(o.albedo, o.albedo * 0.35, groove * 0.85);
    o.roughness = mix(o.roughness, 0.68, groove * 0.75);
    o.ao = mix(o.ao, 0.48, groove * 0.7);
  }
  return o;
}
`;

// Smoked satin obsidian housing with subtle large-scale forged-carbon/anodized sheen
const WGSL_OBSIDIAN_CHASSIS = /* wgsl */ `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let n1 = fbm3(s.world_pos * 4.2, 2);
  o.normal = perturb_normal(s.normal, s.world_pos, n1, 0.004);
  o.roughness = clamp(o.roughness + n1 * 0.04, 0.18, 0.42);
  o.albedo = o.albedo * (0.96 + n1 * 0.06);
  return o;
}
`;

// Deep sapphire crystal core with razor-crisp glowing Voronoi hydrogen veins
const WGSL_HYDROGEN_CORE = /* wgsl */ `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let cpu_load = clamp(s.params[0].x, 0.0, 1.0);
  let pulse_phase = s.params[0].y;

  let flow = vec3f(s.time * 0.14, -s.time * 0.19, s.time * 0.10);
  let vor = voronoi3(s.world_pos * 5.2 + flow);
  let vein = 1.0 - smoothstep(0.0, 0.11, vor.y - vor.x);
  let swirl = fbm3(s.world_pos * 3.0 - flow * 0.7, 3) * 0.5 + 0.5;

  let cool_col = srgb_to_linear(vec3f(0.16, 0.86, 1.0));
  let hot_col = srgb_to_linear(vec3f(1.0, 0.40, 0.16));
  let vein_tint = mix(cool_col, hot_col, cpu_load);

  let breath = 0.88 + 0.12 * sin(pulse_phase);
  let glow = (vein * 1.15 + swirl * 0.18) * breath;

  o.normal = perturb_normal(s.normal, s.world_pos, vein * 0.5 + swirl * 0.25, 0.022);
  o.albedo = mix(srgb_to_linear(vec3f(0.02, 0.06, 0.12)), vein_tint, vein * 0.45);
  o.roughness = mix(0.10, 0.28, swirl);
  o.metalness = 0.18;
  o.emissive = vein_tint * (0.28 + glow * (1.2 + cpu_load * 0.55));
  return o;
}
`;

/** Build a faceted diamond-sectioned lance clock hand pointing along +Y. */
function buildLanceHand(
  length: number,
  tail: number,
  halfWidth: number,
  spineZ: number
): Geometry3D {
  const shoulderY = length * 0.15;
  const positions = [
    0, length, 0, // 0: tip
    0, -tail, 0, // 1: tail
    -halfWidth, shoulderY, 0, // 2: left shoulder
    halfWidth, shoulderY, 0, // 3: right shoulder
    0, shoulderY, spineZ, // 4: front spine
    0, shoulderY, -spineZ * 0.55, // 5: back spine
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
  return { positions, indices };
}

/** Build a chamfered bezel ring around the Z axis. */
function buildChamferedBezel(
  innerR: number,
  outerR: number,
  halfDepth: number,
  chamfer: number,
  segments: number
): Geometry3D {
  const profile: [number, number][] = [
    [innerR, -halfDepth],
    [outerR - chamfer, -halfDepth],
    [outerR, -halfDepth + chamfer],
    [outerR, halfDepth - chamfer],
    [outerR - chamfer, halfDepth],
    [innerR, halfDepth],
  ];
  const pLen = profile.length;
  const positions: number[] = [];
  const indices: number[] = [];

  for (let s = 0; s <= segments; s++) {
    const theta = (s / segments) * Math.PI * 2;
    const ct = Math.cos(theta);
    const st = Math.sin(theta);
    for (let p = 0; p < pLen; p++) {
      const [r, z] = profile[p];
      positions.push(r * ct, r * st, z);
    }
  }

  for (let s = 0; s < segments; s++) {
    const row0 = s * pLen;
    const row1 = (s + 1) * pLen;
    for (let p = 0; p < pLen; p++) {
      const pn = (p + 1) % pLen;
      const a = row0 + p;
      const b = row0 + pn;
      const c = row1 + pn;
      const d = row1 + p;
      indices.push(a, b, c, a, c, d);
    }
  }

  return { positions, indices };
}

/** Build a closed (p, q) torus-knot filament cage around the central core. */
function buildTorusKnot(
  majorR: number,
  minorR: number,
  tubeR: number,
  pTurns: number,
  qTurns: number,
  steps: number,
  radialSegs: number
): Geometry3D {
  const positions: number[] = [];
  const indices: number[] = [];
  const centers: Vec3[] = [];

  for (let i = 0; i <= steps; i++) {
    const t = (i / steps) * Math.PI * 2;
    const r = majorR + minorR * Math.cos(qTurns * t);
    centers.push([
      r * Math.cos(pTurns * t),
      r * Math.sin(pTurns * t),
      minorR * Math.sin(qTurns * t),
    ]);
  }

  for (let i = 0; i <= steps; i++) {
    const p = centers[i];
    const pPrev = centers[(i - 1 + steps) % steps];
    const pNext = centers[(i + 1) % steps];
    const tx = pNext[0] - pPrev[0];
    const ty = pNext[1] - pPrev[1];
    const tz = pNext[2] - pPrev[2];
    const tLen = Math.hypot(tx, ty, tz) || 1;
    const T: Vec3 = [tx / tLen, ty / tLen, tz / tLen];

    const pLen = Math.hypot(p[0], p[1], p[2]) || 1;
    const N0: Vec3 = [p[0] / pLen, p[1] / pLen, p[2] / pLen];
    const bx = T[1] * N0[2] - T[2] * N0[1];
    const by = T[2] * N0[0] - T[0] * N0[2];
    const bz = T[0] * N0[1] - T[1] * N0[0];
    const bLen = Math.hypot(bx, by, bz) || 1;
    const B: Vec3 = [bx / bLen, by / bLen, bz / bLen];
    const N: Vec3 = [
      B[1] * T[2] - B[2] * T[1],
      B[2] * T[0] - B[0] * T[2],
      B[0] * T[1] - B[1] * T[0],
    ];

    for (let j = 0; j <= radialSegs; j++) {
      const a = (j / radialSegs) * Math.PI * 2;
      const ca = Math.cos(a) * tubeR;
      const sa = Math.sin(a) * tubeR;
      positions.push(
        p[0] + N[0] * ca + B[0] * sa,
        p[1] + N[1] * ca + B[1] * sa,
        p[2] + N[2] * ca + B[2] * sa
      );
    }
  }

  const stride = radialSegs + 1;
  for (let i = 0; i < steps; i++) {
    for (let j = 0; j < radialSegs; j++) {
      const a = i * stride + j;
      const b = (i + 1) * stride + j;
      const c = (i + 1) * stride + (j + 1);
      const d = i * stride + (j + 1);
      indices.push(a, b, c, a, c, d);
    }
  }

  return { positions, indices };
}

// Precompute static procedural meshes once at module load
const GEO_BEZEL = buildChamferedBezel(1.16, 1.34, 0.14, 0.045, 72);
const GEO_INNER_CHAPTER = buildChamferedBezel(0.95, 1.07, 0.065, 0.018, 64);
const GEO_HOUR_HAND = buildLanceHand(0.62, 0.16, 0.056, 0.032);
const GEO_MINUTE_HAND = buildLanceHand(0.90, 0.2, 0.038, 0.026);
const GEO_SECOND_HAND = buildLanceHand(1.02, 0.28, 0.018, 0.018);
const GEO_TORUS_KNOT = buildTorusKnot(0.32, 0.12, 0.019, 2, 3, 128, 10);

export default function ChronometerWidget() {
  const time = useSource("system.time") as TimeSourceData | undefined;
  const cpu = useSource("system.cpu") as CpuSourceData | undefined;
  const mem = useSource("system.memory") as MemorySourceData | undefined;
  const vol = useSource<VolumeSourceData>("audio.volume");

  const toggleMute = useAction("toggle_mute");
  const [viewMode, setViewMode] = usePersistedState<"sculpt" | "dial">(
    "viewMode",
    "sculpt"
  );

  const unixMs = time?.unixMs ?? 0;
  const secFloat = (unixMs % 60000) / 1000;
  const hrNum = Number(time?.hour ?? "10") % 12;
  const minNum = Number(time?.minute ?? "10");
  const secNum = Number(time?.second ?? "0");

  const cpuUsage = Math.max(0, Math.min(100, cpu?.usage ?? 18));
  const cpuNorm = cpuUsage / 100;
  const memUsage = Math.max(0, Math.min(100, mem?.usagePercent ?? 45));
  const memNorm = memUsage / 100;
  const volPct = vol?.muted ? 0 : Math.max(0, Math.min(100, vol?.volume ?? 32));

  const secAngle = -(secFloat / 60) * Math.PI * 2;
  const minAngle = -((minNum + secFloat / 60) / 60) * Math.PI * 2;
  const hrAngle = -((hrNum + minNum / 60) / 12) * Math.PI * 2;

  const kineticPhase = (unixMs / 1000) * 0.45;
  const outerGimbalTilt = Math.sin(kineticPhase * 0.7) * 0.34 + 0.44;
  const innerGimbalTilt = Math.cos(kineticPhase * 0.95) * 0.44 - 0.34;
  const knotSpin = kineticPhase * (0.9 + cpuNorm * 1.8);

  const draw3D = (ctx: CanvasContext3D) => {
    ctx.clear(null);

    // Distance ~6.55 at fov=38 frames the entire crown (with top margin) + telemetry arcs in upper 73%
    const camPos: Vec3 =
      viewMode === "sculpt" ? [1.32, 0.42, 6.55] : [0.0, -0.18, 6.65];
    ctx.camera(camPos, [0.0, -0.26, 0.0], { fov: 38 });

    ctx.environment({ wgsl: SKY_WGSL, intensity: 1.35, background: false });
    ctx.toneMapping("neutral");
    ctx.exposure(1.06);
    ctx.bloom({ threshold: 1.05, strength: 0.36, radius: 0.45 });

    // Key warm directional light
    ctx.light("directional", {
      position: [3.6, 5.0, 4.4],
      target: [0, 0.2, 0],
      color: "#fff2dc",
      intensity: 2.9,
      castShadow: true,
      shadowMapSize: 2048,
      shadowRadius: 2,
      shadowBias: -0.0005,
      shadowNormalBias: 0.02,
    });

    // Cool cyan rim light
    ctx.light("directional", {
      position: [-4.0, 2.0, -2.8],
      target: [0, 0.2, 0],
      color: "#76cbff",
      intensity: 1.9,
    });

    // Internal core point light
    ctx.light("point", {
      position: [0, 0.22, 0.28],
      color: cpuNorm > 0.65 ? "#ff7e47" : "#42e4ff",
      intensity: 3.4 + cpuNorm * 2.2,
      distance: 3.4,
      decay: 2,
    });

    ctx.ambient("#8da4c2", 0.18);

    // Master sculpture elevated at y = 0.14 so crown has top margin and bottom HUD sits in open air
    ctx.group({ position: [0, 0.14, 0] }, () => {
      // 1. Outer Smoked Obsidian Chassis Bezel
      ctx.geometry(GEO_BEZEL, {
        key: "outer-bezel",
        color: "#1b212b",
        metalness: 0.84,
        roughness: 0.26,
        wgsl: WGSL_OBSIDIAN_CHASSIS,
        castShadow: true,
        receiveShadow: true,
      });

      // Outer brushed champagne-brass collar
      ctx.torus({
        key: "outer-brass-lip",
        radius: 1.34,
        tube: 0.026,
        segments: 72,
        position: [0, 0, 0.08],
        color: "#dca75c",
        metalness: 0.96,
        roughness: 0.2,
        wgsl: WGSL_BRUSHED_METAL,
        uniforms: [42, 0, 0.0022, 0],
        castShadow: true,
        receiveShadow: true,
      });

      // Top suspension crown & bow loop
      ctx.group({ position: [0, 1.4, 0] }, () => {
        ctx.cylinder({
          radius: 0.085,
          height: 0.2,
          color: "#dca75c",
          metalness: 0.96,
          roughness: 0.2,
          castShadow: true,
        });
        ctx.cylinder({
          position: [0, 0.1, 0],
          radius: 0.115,
          height: 0.06,
          color: "#222936",
          metalness: 0.88,
          roughness: 0.26,
          castShadow: true,
        });
        ctx.torus({
          position: [0, 0.22, 0],
          radius: 0.155,
          tube: 0.028,
          segments: 48,
          color: "#e2b268",
          metalness: 0.96,
          roughness: 0.18,
          castShadow: true,
        });
      });

      // 2. Inner Chapter Ring (satin palladium with 60 engraved tick notches)
      ctx.geometry(GEO_INNER_CHAPTER, {
        key: "chapter-ring",
        position: [0, 0, 0.05],
        color: "#a8b6c9",
        metalness: 0.92,
        roughness: 0.22,
        wgsl: WGSL_BRUSHED_METAL,
        uniforms: [52, 60, 0.002, 0],
        castShadow: true,
        receiveShadow: true,
      });

      // 3. Diagonal Skeleton Bridge Struts + Central Spider Hub behind gimbals
      ctx.torus({
        key: "skeleton-spider-hub",
        position: [0, 0, -0.14],
        radius: 0.44,
        tube: 0.024,
        segments: 56,
        color: "#222936",
        metalness: 0.88,
        roughness: 0.26,
        castShadow: true,
        receiveShadow: true,
      });
      for (const deg of [45, 135, 225, 315]) {
        const rad = (deg * Math.PI) / 180;
        const midR = 0.71;
        ctx.box({
          position: [Math.cos(rad) * midR, Math.sin(rad) * midR, -0.14],
          rotation: [0, 0, rad],
          width: 0.54,
          height: 0.055,
          depth: 0.032,
          color: "#252c38",
          metalness: 0.88,
          roughness: 0.28,
          castShadow: true,
          receiveShadow: true,
        });
        ctx.cylinder({
          position: [Math.cos(rad) * 0.95, Math.sin(rad) * 0.95, -0.115],
          rotation: [Math.PI / 2, 0, 0],
          radius: 0.024,
          height: 0.028,
          color: "#e2b268",
          metalness: 0.95,
          roughness: 0.18,
        });
        ctx.cylinder({
          position: [Math.cos(rad) * 0.44, Math.sin(rad) * 0.44, -0.115],
          rotation: [Math.PI / 2, 0, 0],
          radius: 0.02,
          height: 0.026,
          color: "#e2b268",
          metalness: 0.95,
          roughness: 0.18,
        });
      }

      // 4. Instanced 60 Minute/Second Batons + 12 Cardinal Hour Markers
      const tickInstances: Instance3D[] = [];
      for (let i = 0; i < 60; i++) {
        const ang = (i / 60) * Math.PI * 2;
        const isHour = i % 5 === 0;
        const isQuarter = i % 15 === 0;
        const isCurrentSec = i === Math.floor(secNum);

        const r = isHour ? 1.005 : 1.015;
        const x = Math.sin(ang) * r;
        const y = Math.cos(ang) * r;

        const sx = isQuarter ? 0.042 : isHour ? 0.028 : 0.012;
        const sy = isQuarter ? 0.14 : isHour ? 0.105 : 0.052;
        const sz = isHour ? 0.04 : 0.02;

        let tint = isHour ? "#e8b96a" : "#c0cde0";
        if (isCurrentSec) tint = "#4ce8ff";

        tickInstances.push({
          position: [x, y, 0.12],
          rotation: [0, 0, -ang],
          scale: [sx, sy, sz],
          color: tint,
        });
      }
      ctx.instances("box", tickInstances, {
        key: "chapter-ticks",
        metalness: 0.92,
        roughness: 0.18,
        castShadow: true,
        receiveShadow: true,
      });

      // 5. Lower Crescent Telemetry Arcs (Left = CPU Load, Right = RAM Usage)
      const arcSegments = 16;
      const telInstances: Instance3D[] = [];
      for (let i = 0; i < arcSegments; i++) {
        const frac = i / (arcSegments - 1);
        const leftAng = ((200 + frac * 54) * Math.PI) / 180;
        const cpuLit = frac <= cpuNorm;
        telInstances.push({
          position: [Math.cos(leftAng) * 1.46, Math.sin(leftAng) * 1.46, 0.02],
          rotation: [0, 0, leftAng + Math.PI / 2],
          scale: [0.032, cpuLit ? 0.088 : 0.052, 0.032],
          color: cpuLit
            ? cpuNorm > 0.72
              ? "#ff7846"
              : "#38e8ff"
            : "#27303d",
        });

        const rightAng = ((-20 - frac * 54) * Math.PI) / 180;
        const memLit = frac <= memNorm;
        telInstances.push({
          position: [Math.cos(rightAng) * 1.46, Math.sin(rightAng) * 1.46, 0.02],
          rotation: [0, 0, rightAng + Math.PI / 2],
          scale: [0.032, memLit ? 0.088 : 0.052, 0.032],
          color: memLit ? "#f0be64" : "#27303d",
        });
      }
      ctx.instances("box", telInstances, {
        key: "telemetry-arcs",
        metalness: 0.55,
        roughness: 0.25,
        emissive: "#1a2836",
        emissiveIntensity: 0.55,
      });

      // 6. Nested Armillary Gimbal Rings + Ruby Jewel Pivot Pins
      ctx.group(
        { rotation: [outerGimbalTilt, 0.36 + minAngle * 0.15, 0.2] },
        () => {
          ctx.torus({
            key: "gimbal-outer-brass",
            radius: 0.82,
            tube: 0.034,
            segments: 64,
            color: "#e2ab5c",
            metalness: 0.96,
            roughness: 0.18,
            wgsl: WGSL_BRUSHED_METAL,
            uniforms: [36, 24, 0.002, 0],
            castShadow: true,
            receiveShadow: true,
          });
          for (const sign of [-1, 1]) {
            // Trunnion collar & ruby jewel seated on outer gimbal ring
            ctx.cylinder({
              position: [sign * 0.82, 0, 0],
              rotation: [0, 0, Math.PI / 2],
              radius: 0.044,
              height: 0.085,
              color: "#252c38",
              metalness: 0.9,
              roughness: 0.24,
            });
            ctx.cylinder({
              position: [sign * 0.72, 0, 0],
              rotation: [0, 0, Math.PI / 2],
              radius: 0.018,
              height: 0.20,
              color: "#cfd7e3",
              metalness: 0.94,
              roughness: 0.18,
            });
            ctx.sphere({
              position: [sign * 0.82, 0, 0.045],
              radius: 0.024,
              color: "#d91e48",
              metalness: 0.1,
              roughness: 0.08,
              emissive: "#8a0c28",
              emissiveIntensity: 0.65,
            });
          }

          // Inner Palladium Gimbal Ring
          ctx.group({ rotation: [innerGimbalTilt, 0.65, -0.3] }, () => {
            ctx.torus({
              key: "gimbal-inner-steel",
              radius: 0.61,
              tube: 0.026,
              segments: 64,
              color: "#d4dde9",
              metalness: 0.95,
              roughness: 0.16,
              wgsl: WGSL_BRUSHED_METAL,
              uniforms: [44, 0, 0.0018, 0],
              castShadow: true,
              receiveShadow: true,
            });

            // Closed Torus-Knot Sculpted Cage around the hydrogen core
            ctx.geometry(GEO_TORUS_KNOT, {
              key: "torus-knot-cage",
              rotation: [0.35, knotSpin, 0.25],
              color: "#e8b96a",
              metalness: 0.96,
              roughness: 0.17,
              castShadow: true,
            });
          });
        }
      );

      // 7. Central Sapphire-Hydrogen Core
      ctx.icosphere({
        key: "hydrogen-core",
        radius: 0.23,
        segments: 4,
        color: "#0b2238",
        wgsl: WGSL_HYDROGEN_CORE,
        uniforms: [cpuNorm, kineticPhase * 2.2, 0, 0],
        castShadow: false,
      });

      // 8. Faceted Horological Hands (Heat-Blued Steel + 18k Rose Brass + Coral Second)
      ctx.group({ position: [0, 0, 0.28] }, () => {
        // Hour hand (warm 18k rose brass)
        ctx.geometry(GEO_HOUR_HAND, {
          key: "hour-hand",
          rotation: [0, 0, hrAngle],
          position: [0, 0, 0.0],
          color: "#eab96b",
          metalness: 0.95,
          roughness: 0.18,
          castShadow: true,
        });
        // Minute hand (classic Breguet heat-blued steel for crisp contrast)
        ctx.geometry(GEO_MINUTE_HAND, {
          key: "minute-hand",
          rotation: [0, 0, minAngle],
          position: [0, 0, 0.045],
          color: "#22538f",
          metalness: 0.88,
          roughness: 0.16,
          castShadow: true,
        });
        // Second hand (luminous coral-amber)
        ctx.geometry(GEO_SECOND_HAND, {
          key: "second-hand",
          rotation: [0, 0, secAngle],
          position: [0, 0, 0.088],
          color: "#ff6342",
          metalness: 0.65,
          roughness: 0.2,
          emissive: "#ff5630",
          emissiveIntensity: 1.1,
          castShadow: true,
        });
        // Center pinion cap & jewel
        ctx.cylinder({
          position: [0, 0, 0.05],
          rotation: [Math.PI / 2, 0, 0],
          radius: 0.066,
          height: 0.12,
          color: "#dca75c",
          metalness: 0.96,
          roughness: 0.18,
          castShadow: true,
        });
        ctx.sphere({
          position: [0, 0, 0.115],
          radius: 0.035,
          color: "#38e8ff",
          metalness: 0.2,
          roughness: 0.08,
          emissive: "#38e8ff",
          emissiveIntensity: 1.35,
        });
      });
    });
  };

  const shadowText = "0 1px 4px rgba(0, 0, 0, 0.88)";

  return (
    <div
      style={{
        position: "relative",
        width: W,
        height: H,
        overflow: "hidden",
      }}
    >
      <canvas3d width={W} height={H} draw={draw3D} />

      {/* Top-right subtle perspective toggle chip */}
      <div
        onClick={() =>
          setViewMode((prev) => (prev === "sculpt" ? "dial" : "sculpt"))
        }
        style={{
          position: "absolute",
          top: 10,
          right: 12,
          padding: [4, 9],
          borderRadius: 999,
          background: "rgba(16, 22, 32, 0.56)",
          borderWidth: 1,
          borderColor: "rgba(255, 255, 255, 0.14)",
          color: "rgba(232, 240, 250, 0.92)",
          fontSize: 9,
          fontWeight: "semibold",
          letterSpacing: 1.2,
          textShadow: shadowText,
          _hover: {
            background: "rgba(28, 38, 54, 0.8)",
            color: "#ffffff",
          },
        }}
      >
        {viewMode === "sculpt" ? "3D ORBIT" : "DIAL FACE"}
      </div>

      {/* Frameless floating typography in open negative space below the astrolabe */}
      <div
        style={{
          position: "absolute",
          left: 20,
          right: 20,
          bottom: 14,
          display: "flex",
          flexDirection: "column",
          alignItems: "center",
          gap: 4,
        }}
      >
        <div
          style={{
            display: "flex",
            flexDirection: "row",
            alignItems: "baseline",
            gap: 4,
          }}
        >
          <span
            style={{
              fontFamily: "Segoe UI Variable Display",
              fontSize: 38,
              fontWeight: "medium",
              fontVariant: "tabular-nums",
              letterSpacing: -0.5,
              color: "#f6f8fc",
              textShadow: shadowText,
            }}
          >
            {time?.timeHm ?? "00:00"}
          </span>
          <span
            style={{
              fontFamily: "Segoe UI Variable Display",
              fontSize: 17,
              fontWeight: "semibold",
              fontVariant: "tabular-nums",
              color: "#efc068",
              textShadow: shadowText,
            }}
          >
            :{time?.second ?? "00"}
          </span>
        </div>

        <span
          style={{
            fontFamily: "Segoe UI",
            fontSize: 10,
            fontWeight: "semibold",
            letterSpacing: 2.0,
            color: "rgba(222, 232, 245, 0.88)",
            textShadow: shadowText,
          }}
        >
          {(time?.dateDisplay ?? "CHRONOMETER").toUpperCase()}
        </span>

        <div
          style={{
            display: "flex",
            flexDirection: "row",
            alignItems: "center",
            justifyContent: "center",
            gap: 14,
            marginTop: 2,
          }}
        >
          <div style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 5 }}>
            <div
              style={{
                width: 6,
                height: 6,
                borderRadius: 3,
                background: cpuNorm > 0.72 ? "#ff7846" : "#38e8ff",
              }}
            />
            <span
              style={{
                fontSize: 11,
                fontWeight: "medium",
                fontVariant: "tabular-nums",
                color: "rgba(238, 244, 252, 0.94)",
                textShadow: shadowText,
              }}
            >
              CPU {Math.round(cpuUsage)}%
            </span>
          </div>

          <div style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 5 }}>
            <div
              style={{
                width: 6,
                height: 6,
                borderRadius: 3,
                background: "#f0be64",
              }}
            />
            <span
              style={{
                fontSize: 11,
                fontWeight: "medium",
                fontVariant: "tabular-nums",
                color: "rgba(238, 244, 252, 0.94)",
                textShadow: shadowText,
              }}
            >
              RAM {Math.round(memUsage)}%
            </span>
          </div>

          <div
            onClick={() => toggleMute()}
            style={{
              display: "flex",
              flexDirection: "row",
              alignItems: "center",
              gap: 5,
              padding: [2, 6],
              borderRadius: 6,
              _hover: { background: "rgba(255, 255, 255, 0.1)" },
            }}
          >
            <div
              style={{
                width: 6,
                height: 6,
                borderRadius: 3,
                background: vol?.muted ? "#ff5a5f" : "#94a3b8",
              }}
            />
            <span
              style={{
                fontSize: 11,
                fontWeight: "medium",
                fontVariant: "tabular-nums",
                color: vol?.muted ? "#ff8a8e" : "rgba(238, 244, 252, 0.94)",
                textShadow: shadowText,
              }}
            >
              {vol?.muted ? "MUTED" : `VOL ${volPct}%`}
            </span>
          </div>
        </div>
      </div>
    </div>
  );
}
