// Aether Neon Chronograph — Kinetic 3D Astrolabe & Telemetry Desktop Widget

const SKY_IBL_WGSL = `
fn sky(dir: vec3f) -> vec3f {
  let d = normalize(dir);
  let base = mix(vec3f(0.014, 0.018, 0.038), vec3f(0.075, 0.11, 0.21), smoothstep(-0.35, 0.85, d.y));
  let key_strip = pow(max(dot(d, normalize(vec3f(0.20, 0.90, 0.38))), 0.0), 20.0) * vec3f(2.4, 2.65, 3.05);
  let cyan_box = pow(max(dot(d, normalize(vec3f(-0.76, 0.48, 0.44))), 0.0), 8.0) * vec3f(0.18, 2.0, 2.75);
  let mag_rim = pow(max(dot(d, normalize(vec3f(0.82, 0.10, -0.56))), 0.0), 8.0) * vec3f(2.25, 0.28, 1.32);
  let gold_glow = pow(max(dot(d, normalize(vec3f(0.55, -0.15, 0.82))), 0.0), 14.0) * vec3f(1.80, 1.05, 0.34);
  return base + key_strip + cyan_box + mag_rim + gold_glow;
}
`;

// Smooth iridescent obsidian crystal with luminous cyan-magenta Voronoi plasma fissures
const CORE_CRYSTAL_WGSL = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let p = s.world_pos * 2.35;
  let t = s.time * 0.36;
  let load = clamp(s.params[0].x, 0.0, 1.0);

  let v = voronoi3(p + vec3f(0.0, t * 0.18, 0.0));
  let edge = clamp(v.y - v.x, 0.0, 1.0);
  let crack = smoothstep(0.16, 0.025, edge);
  let halo = smoothstep(0.32, 0.05, edge);
  let n = fbm3(p * 0.85 - vec3f(t * 0.10, 0.0, t * 0.08), 3) * 0.5 + 0.5;

  // Smooth faceted relief without high-frequency sparkle noise
  let bump_h = (1.0 - halo) * 0.55 + n * 0.25;
  o.normal = perturb_normal(o.normal, s.world_pos, bump_h, 0.12);

  let ndotv = clamp(dot(normalize(o.normal), normalize(s.view_dir)), 0.0, 1.0);
  let fresnel = pow(1.0 - ndotv, 2.8);

  let cyan = srgb_to_linear(vec3f(0.05, 0.94, 1.0));
  let magenta = srgb_to_linear(vec3f(1.0, 0.16, 0.60));
  let deep_obs = srgb_to_linear(vec3f(0.035, 0.055, 0.11));

  let vein_col = mix(cyan, magenta, smoothstep(0.28, 0.74, n));
  o.albedo = mix(deep_obs, vein_col * 0.28, halo * 0.55);
  o.roughness = mix(0.16, 0.34, crack);
  o.metalness = mix(0.84, 0.15, crack);

  let pulse = 0.88 + 0.12 * sin(t * 2.0 + n * 6.283);
  let glow = 1.65 + load * 0.95;
  o.emissive = vein_col * (crack * glow + halo * 0.24) * pulse + cyan * fresnel * 0.75;
  return o;
}
`;

// Clean precision-milled gunmetal titanium ring with inlaid luminescent cyan meridian groove
const OUTER_RING_WGSL = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let angle = s.uv.x * 6.2831853;
  let tube_u = s.uv.y * 6.2831853;

  // Soft architectural lathe contour (low-frequency, zero aliasing)
  let contour = cos(tube_u * 4.0) * 0.5 + 0.5;
  o.normal = perturb_normal(o.normal, s.world_pos, contour, 0.035);
  o.roughness = mix(0.20, 0.30, contour);
  o.metalness = 0.92;

  let band = smoothstep(0.14, 0.03, abs(sin(tube_u)));
  let ticks = smoothstep(0.75, 0.93, abs(cos(angle * 30.0)));
  let cyan = srgb_to_linear(vec3f(0.06, 0.92, 1.0));
  o.emissive = cyan * band * (0.30 + 1.10 * ticks);
  return o;
}
`;

// Smooth liquid-chrome conduit with dual counter-propagating neon energy waves
const PLASMA_RING_WGSL = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let u = s.uv.x;
  let v = s.uv.y;
  let wave1 = pow(0.5 + 0.5 * sin((u * 2.0 - s.time * 0.36) * 6.2831853), 4.0);
  let wave2 = pow(0.5 + 0.5 * sin((u * 2.0 + 0.5 + s.time * 0.24) * 6.2831853), 4.5);
  let stripe = smoothstep(0.24, 0.05, abs(fract(v * 2.0) - 0.5));
  let cyan = srgb_to_linear(vec3f(0.05, 0.95, 1.0));
  let mag = srgb_to_linear(vec3f(1.0, 0.16, 0.62));
  o.emissive = (cyan * wave1 * 1.55 + mag * wave2 * 1.85) * (0.28 + 0.85 * stripe);
  o.roughness = 0.16;
  o.metalness = 0.92;
  return o;
}
`;

// Satin dark-obsidian astrolabe dais with crisp, anti-aliased engraved calibration rings
const BASE_DIAL_WGSL = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let xz = s.world_pos.xz;
  let r = length(xz);
  let ang = atan2(xz.y, xz.x);

  // Softly anti-aliased concentric astrolabe calibration circles
  let ring1 = smoothstep(0.026, 0.006, abs(r - 0.52));
  let ring2 = smoothstep(0.024, 0.006, abs(r - 0.88));
  let ring3 = smoothstep(0.028, 0.006, abs(r - 1.18));

  // Clean 12-sector compass lines
  let radial = smoothstep(0.980, 0.996, abs(cos(ang * 6.0)))
    * smoothstep(0.48, 0.56, r)
    * smoothstep(1.20, 1.13, r);

  // Outer degree ticks
  let ticks = smoothstep(0.975, 0.995, abs(cos(ang * 24.0)))
    * smoothstep(0.92, 0.97, r)
    * smoothstep(1.16, 1.11, r);

  // Clean satin slate finish (no noisy high-frequency sparkle)
  let soft_sheen = smoothstep(1.25, 0.15, r);
  o.roughness = mix(0.46, 0.32, soft_sheen);
  o.metalness = 0.62;

  let cyan = srgb_to_linear(vec3f(0.06, 0.88, 1.0));
  let gold = srgb_to_linear(vec3f(1.0, 0.68, 0.30));
  let top_mask = smoothstep(0.5, 0.92, s.normal.y);
  o.emissive = top_mask * (
    (ring1 * 0.52 + ring2 * 0.38 + ring3 * 0.85 + radial * 0.34) * cyan * 0.72
    + ticks * 0.45 * gold
  );
  return o;
}
`;

// Custom faceted diamond-blade pylon geometry (CCW outward winding)
function buildCrystalFinGeometry() {
  const positions = [
    0.0, 0.050, 0.0,
    0.0, -0.050, 0.0,
    0.055, 0.0, 0.038,
    0.055, 0.0, -0.038,
    0.30, 0.0, 0.0,
    -0.05, 0.0, 0.0,
  ];
  const indices = [
    0, 2, 4,
    2, 1, 4,
    3, 0, 4,
    1, 3, 4,
    0, 5, 2,
    2, 5, 1,
    3, 5, 0,
    1, 5, 3,
  ];
  return { positions, indices };
}

const CRYSTAL_FIN_GEO = buildCrystalFinGeometry();

// Sculpted quantum dust halo kept tightly around the astrolabe (clean negative space for HUD)
const QUANTUM_MOTES = Array.from({ length: 84 }, (_, i) => {
  const frac = i / 84;
  const angle = i * 2.3999632;
  const r = 0.84 + Math.pow(frac, 0.78) * 0.72;
  const y = Math.sin(i * 1.91) * (0.24 + frac * 0.48);
  const s = 0.010 + ((i * 29) % 8) * 0.0014;
  const palette = ["#4df4ff", "#9b87f5", "#ff52a8", "#f7be68", "#bceeff"];
  return {
    position: [Math.cos(angle) * r, y, Math.sin(angle) * r] as [number, number, number],
    rotation: [i * 0.4, i * 0.7, i * 0.2] as [number, number, number],
    scale: s,
    color: palette[i % palette.length],
  };
});

export default function EvalNeon3D() {
  const time = useSource("system.time") || {};
  const cpu = useSource("system.cpu") || {};
  const mem = useSource("system.memory") || {};
  const gpu = useSource("system.gpu") || {};

  const [orbit, setOrbit] = useState({ yaw: 26, pitch: 18 });

  const hourStr = String(time.hour || "02").padStart(2, "0");
  const minStr = String(time.minute || "42").padStart(2, "0");
  const secNum = Number(time.second || 28);
  const secStr = String(secNum).padStart(2, "0");
  const rawDate = String(time.dateDisplay || "SAT, NOV 28").toUpperCase();
  const dateLabel = rawDate.replace(/,\s*/g, " · ");

  const cpuPct = Math.max(0, Math.min(100, Math.round(Number(cpu.usage) || 0)));
  const memPct = Math.max(0, Math.min(100, Math.round(Number(mem.usagePercent) || 0)));
  const memUsed = Number(mem.usedGb || 0).toFixed(1);
  const memTotal = Math.round(Number(mem.totalGb || 0));
  const coreCount = Number(cpu.coreCount || 0);

  const vramUsed = Math.round(Number(gpu.vramUsedMb || 0));
  const vramBudget = Math.round(Number(gpu.vramBudgetMb || 0));
  const hasGpuUsage = typeof gpu.usage === "number";
  const vramPctRaw = vramBudget > 0 ? (vramUsed / vramBudget) * 100 : 0;
  const gpuPct = hasGpuUsage
    ? Math.max(0, Math.min(100, Math.round(gpu.usage)))
    : Math.max(0, Math.min(100, Math.round(vramPctRaw)));
  const gpuRightText = hasGpuUsage
    ? `${gpuPct}%`
    : vramUsed > 0
      ? vramUsed >= 1024
        ? `${(vramUsed / 1024).toFixed(1)}G`
        : `${vramUsed}M`
      : `${gpuPct}%`;
  const gpuBarPct = hasGpuUsage ? gpuPct : vramPctRaw > 0 ? Math.max(6, vramPctRaw) : 4;

  const deg2rad = Math.PI / 180;
  const spinDeg = secNum * 6 + orbit.yaw;
  const spinRad = spinDeg * deg2rad;
  const cpuLoad = cpuPct / 100;

  // 60 precision chronograph dial indices around outer meridian
  const dialTicks = Array.from({ length: 60 }, (_, i) => {
    const a = (i / 60) * Math.PI * 2;
    const isMajor = i % 5 === 0;
    const r = isMajor ? 1.03 : 1.05;
    return {
      position: [Math.cos(a) * r, 0, Math.sin(a) * r] as [number, number, number],
      rotation: [0, -a, 0] as [number, number, number],
      scale: (isMajor ? [0.092, 0.022, 0.022] : [0.048, 0.012, 0.012]) as [number, number, number],
      color: isMajor ? (i % 15 === 0 ? "#4df4ff" : "#f6b468") : "#7b90ad",
    };
  });

  const telemetryRows = [
    {
      label: "CPU",
      valueText: `${cpuPct}%`,
      barPct: Math.max(4, cpuPct),
      color: "#2de8ff",
      glow: "rgba(45, 232, 255, 0.55)",
    },
    {
      label: "MEM",
      valueText: `${memPct}%`,
      barPct: Math.max(4, memPct),
      color: "#f6b458",
      glow: "rgba(246, 180, 88, 0.55)",
    },
    {
      label: hasGpuUsage ? "GPU" : "VRAM",
      valueText: gpuRightText,
      barPct: gpuBarPct,
      color: "#ff48a4",
      glow: "rgba(255, 72, 164, 0.55)",
    },
  ];

  return (
    <div
      key="aether-root"
      style={{
        position: "relative",
        width: 480,
        height: 270,
        borderRadius: 22,
        overflow: "hidden",
        background:
          "linear-gradient(132deg, rgba(6, 9, 19, 0.93) 0%, rgba(10, 14, 28, 0.88) 54%, rgba(6, 8, 17, 0.95) 100%)",
        borderWidth: 1,
        borderColor: "rgba(86, 224, 255, 0.22)",
        boxShadow: "0 18px 46px rgba(0, 0, 0, 0.58)",
      }}
    >
      {/* Full-bleed native wgpu DX12 3D astrolabe stage (478x268 fits inside 1px root border) */}
      <canvas3d
        key="aether-canvas3d"
        width={478}
        height={268}
        style={{
          position: "absolute",
          top: 0,
          left: 0,
          width: 478,
          height: 268,
        }}
        onDrag={(ev) => {
          const r = typeof ev.ratio === "number" ? ev.ratio : 0.5;
          setOrbit({
            yaw: Math.round((r - 0.5) * 220 + 26),
            pitch: Math.round((r - 0.5) * 34 + 18),
          });
        }}
        draw={(ctx) => {
          ctx.clear(null);
          ctx.toneMapping("aces");
          ctx.exposure(1.08);
          ctx.bloom({ threshold: 0.90, strength: 0.42, radius: 0.56 });

          // Procedural studio-cyberpunk HDR IBL for metallic reflections
          ctx.environment({
            wgsl: SKY_IBL_WGSL,
            intensity: 1.15,
          });

          // Balanced framing: entire astrolabe + engraved base disc sit cleanly in the left ~56%
          ctx.camera([1.02, 1.56, 5.05], [1.02, -0.18, 0.0], { fov: 36 });

          // Physical studio + neon accent lighting
          ctx.light("directional", {
            position: [3.2, 5.4, 3.8],
            target: [0, -0.2, 0],
            color: "#ecf6ff",
            intensity: 3.1,
            castShadow: true,
            shadowRadius: 2.5,
            shadowMapSize: 2048,
            shadowBias: 0.0005,
            shadowNormalBias: 0.02,
          });
          ctx.light("point", {
            position: [-2.2, 1.3, 2.1],
            color: "#18e8ff",
            intensity: 13.5,
            distance: 10,
          });
          ctx.light("point", {
            position: [2.2, -0.4, -1.9],
            color: "#ff2e8c",
            intensity: 12.5,
            distance: 10,
          });
          ctx.light("hemisphere", {
            color: "#527eb8",
            groundColor: "#160d24",
            intensity: 0.45,
          });

          // Grounded engraved obsidian astrolabe dais (catches real directional shadow)
          ctx.cylinder({
            key: "astrolabe-base",
            position: [0, -1.16, 0],
            radius: 1.24,
            height: 0.075,
            segments: 96,
            color: "#0b1120",
            metalness: 0.62,
            roughness: 0.38,
            receiveShadow: true,
            wgsl: BASE_DIAL_WGSL,
          });

          // Bevelled brushed-titanium base collar
          ctx.torus({
            key: "base-rim",
            position: [0, -1.12, 0],
            rotationDeg: [90, 0, 0],
            radius: 1.24,
            tube: 0.022,
            segments: 96,
            color: "#33435e",
            metalness: 0.94,
            roughness: 0.22,
          });

          // Subtle lower under-rim glow accent
          ctx.torus({
            key: "base-under-glow",
            position: [0, -1.19, 0],
            rotationDeg: [90, 0, 0],
            radius: 1.18,
            tube: 0.012,
            segments: 80,
            color: "#0a1828",
            emissive: "#00d8ff",
            emissiveIntensity: 1.25,
          });

          // Sculpted quantum dust halo tightly orbiting the astrolabe
          ctx.group({ position: [0, 0.06, 0], rotation: [0.16, spinRad * 0.18, -0.08] }, () => {
            ctx.instances("octahedron", QUANTUM_MOTES, {
              color: "#ffffff",
              emissive: "#5de8ff",
              emissiveIntensity: 0.95,
              metalness: 0.3,
              roughness: 0.2,
            });
          });

          // Main kinetic astrolabe assembly
          ctx.group({ position: [0, 0.12, 0], rotationDeg: [orbit.pitch * 0.42, orbit.yaw * 0.52, 0] }, () => {
            // 1. Central Voronoi Plasma Quantum Core
            ctx.icosphere({
              key: "quantum-core",
              radius: 0.39,
              segments: 4,
              rotation: [spinRad * 0.26, spinRad * 0.48, 0.28],
              color: "#0d1324",
              metalness: 0.84,
              roughness: 0.16,
              castShadow: true,
              wgsl: CORE_CRYSTAL_WGSL,
              uniforms: [cpuLoad, memPct / 100, gpuPct / 100, 0],
            });

            // 2. Inner Plasma Conduit Ring (travelling dual-neon WGSL wave)
            ctx.torus({
              key: "plasma-ring",
              radius: 0.63,
              tube: 0.034,
              segments: 96,
              rotationDeg: [58, -spinDeg * 0.85, 22],
              color: "#1b2436",
              metalness: 0.92,
              roughness: 0.16,
              castShadow: true,
              wgsl: PLASMA_RING_WGSL,
            });

            // 3. Middle Brushed Rose-Gold Ecliptic Gimbal Ring
            ctx.group({ rotationDeg: [-26, spinDeg * 0.55, 34] }, () => {
              ctx.torus({
                key: "gold-gimbal",
                radius: 0.85,
                tube: 0.032,
                segments: 96,
                color: "#dda26e",
                metalness: 0.95,
                roughness: 0.18,
                castShadow: true,
              });
              ctx.cylinder({
                position: [0.85, 0, 0],
                rotationDeg: [0, 0, 90],
                radius: 0.030,
                height: 0.15,
                color: "#ebc092",
                metalness: 0.96,
                roughness: 0.16,
              });
              ctx.cylinder({
                position: [-0.85, 0, 0],
                rotationDeg: [0, 0, 90],
                radius: 0.030,
                height: 0.15,
                color: "#ebc092",
                metalness: 0.96,
                roughness: 0.16,
              });
            });

            // 4. Delicate Silver-Platinum Equatorial Track
            ctx.torus({
              key: "platinum-track",
              radius: 0.98,
              tube: 0.012,
              segments: 96,
              rotationDeg: [78, spinDeg * 0.35, -24],
              color: "#b8cde6",
              metalness: 0.95,
              roughness: 0.16,
            });

            // 5. Outer Machined Titanium Meridian Ring + 60 Instanced Watch Ticks + 4 Faceted Crystal Fins
            ctx.group({ rotationDeg: [16, -spinDeg * 0.25, -14] }, () => {
              ctx.torus({
                key: "outer-meridian",
                radius: 1.11,
                tube: 0.044,
                segments: 112,
                rotationDeg: [90, 0, 0],
                color: "#243047",
                metalness: 0.92,
                roughness: 0.22,
                castShadow: true,
                wgsl: OUTER_RING_WGSL,
              });

              // 60 precision instanced dial ticks
              ctx.instances("box", dialTicks, {
                color: "#d8e8fa",
                emissive: "#22d3ee",
                emissiveIntensity: 0.55,
                metalness: 0.86,
                roughness: 0.20,
              });

              // 4 custom-geometry sculpted faceted cardinal fins
              for (let k = 0; k < 4; k++) {
                const finAngle = (k * Math.PI) / 2;
                const isCyan = k % 2 === 0;
                ctx.geometry(CRYSTAL_FIN_GEO, {
                  key: `cardinal-fin-${k}`,
                  position: [Math.cos(finAngle) * 1.12, 0, Math.sin(finAngle) * 1.12],
                  rotation: [0, -finAngle, 0],
                  color: "#1e2a3f",
                  emissive: isCyan ? "#12e8ff" : "#ff2e8c",
                  emissiveIntensity: 0.90,
                  metalness: 0.90,
                  roughness: 0.18,
                  castShadow: true,
                });
              }
            });

            // 6. Three Orbiting Telemetry Moons (synced 1:1 with CPU / MEM / GPU)
            const moons = [
              {
                key: "moon-cpu",
                angle: spinRad * 1.2 + 0.55,
                r: 1.22,
                tiltY: 0.34,
                color: "#2de8ff",
                emissive: "#00e5ff",
                radius: 0.068,
              },
              {
                key: "moon-mem",
                angle: -spinRad * 0.78 + 2.45,
                r: 1.00,
                tiltY: -0.38,
                color: "#f8be68",
                emissive: "#ff9e2c",
                radius: 0.062,
              },
              {
                key: "moon-gpu",
                angle: spinRad * 0.92 + 4.35,
                r: 0.76,
                tiltY: 0.48,
                color: "#ff5cb3",
                emissive: "#ff248c",
                radius: 0.058,
              },
            ];

            for (const m of moons) {
              const mx = Math.cos(m.angle) * m.r;
              const mz = Math.sin(m.angle) * m.r;
              const my = Math.sin(m.angle * 1.5) * m.tiltY;
              ctx.group({ position: [mx, my, mz] }, () => {
                ctx.sphere({
                  key: m.key,
                  radius: m.radius,
                  segments: 32,
                  color: m.color,
                  emissive: m.emissive,
                  emissiveIntensity: 1.9,
                  metalness: 0.2,
                  roughness: 0.16,
                  castShadow: true,
                });
                ctx.torus({
                  radius: m.radius * 1.65,
                  tube: 0.011,
                  segments: 40,
                  rotationDeg: [65, spinDeg * 1.5, 20],
                  color: "#dce8fa",
                  metalness: 0.95,
                  roughness: 0.18,
                });
              });
            }
          });
        }}
      />

      {/* Clean top-left micro-badge in calm negative space */}
      <span
        key="stage-caption"
        style={{
          position: "absolute",
          top: 15,
          left: 18,
          fontSize: 8.5,
          fontWeight: "medium",
          letterSpacing: 1.5,
          color: "rgba(155, 212, 240, 0.52)",
          textShadow: "0 1px 6px rgba(0, 0, 0, 0.9)",
        }}
      >
        DX12 PBR · DRAG TO ORBIT
      </span>

      {/* Frameless right-side typographic HUD over open negative space */}
      <div
        key="hud-column"
        style={{
          position: "absolute",
          top: 0,
          right: 0,
          width: 204,
          height: 268,
          paddingTop: 22,
          paddingRight: 22,
          paddingBottom: 20,
          paddingLeft: 8,
          display: "flex",
          flexDirection: "column",
          justifyContent: "space-between",
        }}
      >
        {/* Top identity + digital chronograph */}
        <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
          <div style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 6 }}>
            <div
              style={{
                width: 6,
                height: 6,
                borderRadius: 99,
                background: "#2de8ff",
                boxShadow: "0 0 8px rgba(45, 232, 255, 0.95)",
              }}
            />
            <span
              style={{
                fontSize: 9,
                fontWeight: "semibold",
                letterSpacing: 1.8,
                color: "rgba(130, 236, 255, 0.88)",
                textShadow: "0 1px 6px rgba(0, 0, 0, 0.88)",
              }}
            >
              AETHER · CHRONO
            </span>
          </div>

          <div style={{ display: "flex", flexDirection: "row", alignItems: "flex-end", gap: 3, marginTop: 2 }}>
            <span
              style={{
                fontSize: 40,
                fontWeight: "semibold",
                lineHeight: 1.0,
                letterSpacing: -1.0,
                color: "#f4f8ff",
                fontVariant: "tabular-nums",
                textShadow: "0 2px 14px rgba(0, 0, 0, 0.92)",
              }}
            >
              {`${hourStr}:${minStr}`}
            </span>
            <span
              style={{
                fontSize: 16,
                fontWeight: "semibold",
                lineHeight: 1.25,
                color: "#36ebff",
                fontVariant: "tabular-nums",
                textShadow: "0 2px 8px rgba(0, 0, 0, 0.92)",
              }}
            >
              {`:${secStr}`}
            </span>
          </div>

          <span
            style={{
              fontSize: 10,
              fontWeight: "medium",
              letterSpacing: 1.5,
              color: "rgba(196, 214, 238, 0.70)",
              textShadow: "0 1px 6px rgba(0, 0, 0, 0.88)",
            }}
          >
            {dateLabel}
          </span>
        </div>

        {/* Hairline neon gradient separator */}
        <div
          style={{
            height: 1,
            width: "100%",
            background:
              "linear-gradient(90deg, rgba(45, 232, 255, 0.45) 0%, rgba(255, 72, 164, 0.24) 65%, rgba(255, 255, 255, 0.0) 100%)",
          }}
        />

        {/* Telemetry tracks synced to the 3 orbiting 3D moons */}
        <div style={{ display: "flex", flexDirection: "column", gap: 11 }}>
          {telemetryRows.map((row) => (
            <div key={row.label} style={{ display: "flex", flexDirection: "column", gap: 4 }}>
              <div
                style={{
                  display: "flex",
                  flexDirection: "row",
                  justifyContent: "space-between",
                  alignItems: "center",
                }}
              >
                <div style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 6 }}>
                  <div
                    style={{
                      width: 5,
                      height: 5,
                      borderRadius: 99,
                      background: row.color,
                      boxShadow: `0 0 7px ${row.glow}`,
                    }}
                  />
                  <span
                    style={{
                      fontSize: 10,
                      fontWeight: "semibold",
                      letterSpacing: 1.2,
                      color: "rgba(210, 224, 245, 0.76)",
                      textShadow: "0 1px 5px rgba(0, 0, 0, 0.88)",
                    }}
                  >
                    {row.label}
                  </span>
                </div>
                <span
                  style={{
                    fontSize: 12,
                    fontWeight: "semibold",
                    color: "#f2f7ff",
                    fontVariant: "tabular-nums",
                    textShadow: "0 1px 6px rgba(0, 0, 0, 0.90)",
                  }}
                >
                  {row.valueText}
                </span>
              </div>

              <div
                style={{
                  width: "100%",
                  height: 3,
                  borderRadius: 99,
                  background: "rgba(180, 210, 245, 0.14)",
                  overflow: "hidden",
                }}
              >
                <div
                  style={{
                    width: `${Math.min(100, row.barPct)}%`,
                    height: 3,
                    borderRadius: 99,
                    background: row.color,
                  }}
                />
              </div>
            </div>
          ))}
        </div>

        {/* Subtle system footer */}
        <span
          style={{
            fontSize: 9.5,
            letterSpacing: 0.9,
            color: "rgba(176, 200, 230, 0.60)",
            fontVariant: "tabular-nums",
            maxLines: 1,
            textShadow: "0 1px 5px rgba(0, 0, 0, 0.88)",
          }}
        >
          {coreCount > 0 && memTotal > 0
            ? `${coreCount}C · ${memUsed}/${memTotal} GB`
            : "DX12 PBR · KINETIC ORRERY"}
        </span>
      </div>
    </div>
  );
}
