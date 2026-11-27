const W = 480;
const H = 248;
const STAGE_CX = 132;
const STAGE_CY = 123;

const BACKDROP_WGSL = `
fn hash21(p: vec2<f32>) -> f32 {
  var q = fract(p * vec2<f32>(127.1, 311.7));
  q = q + dot(q, q + 34.2);
  return fract(q.x * q.y);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
  let uv = in.uv;
  let t = u.resolution_time.z;
  let aspect = u.resolution_time.w;
  let core_uv = u.params0.xy;
  let cpu_load = u.params0.z;

  // Deep obsidian-sapphire atelier gradient.
  let top = vec3<f32>(0.028, 0.042, 0.075);
  let bottom = vec3<f32>(0.055, 0.080, 0.132);
  var col = mix(top, bottom, smoothstep(0.0, 1.0, uv.y));

  // Subtle horizontal horizon wash.
  let horizon = exp(-pow((uv.y - 0.56) * 3.2, 2.0)) * 0.032;
  col = col + vec3<f32>(0.18, 0.35, 0.58) * horizon;

  // Atmospheric aura behind the 3D Hydrogen-1 Chronometer.
  let dv = (uv - core_uv) * vec2<f32>(aspect, 1.0);
  let dist = length(dv);
  let aura_inner = exp(-dist * 3.8) * (0.14 + 0.08 * cpu_load);
  let aura_outer = exp(-dist * 1.9) * 0.07;
  col = col + vec3<f32>(0.15, 0.58, 0.85) * aura_inner;
  col = col + vec3<f32>(0.78, 0.58, 0.30) * aura_outer * smoothstep(0.18, 0.48, dist);

  // Subtle engraved astrolabe reticle rings on the backdrop plane.
  let ring1 = exp(-pow((dist - 0.36) * 140.0, 2.0)) * 0.09;
  let ring2 = exp(-pow((dist - 0.46) * 180.0, 2.0)) * 0.05;
  col = col + vec3<f32>(0.55, 0.75, 0.95) * (ring1 + ring2);

  // Sparse twinkling star dust in dark background regions.
  let grid = uv * vec2<f32>(aspect, 1.0) * 42.0;
  let cell = floor(grid);
  let h = hash21(cell);
  if (h > 0.915) {
    let jitter = vec2<f32>(hash21(cell + 5.3), hash21(cell + 11.7)) - 0.5;
    let sd = length(fract(grid) - 0.5 - jitter * 0.55);
    let tw = 0.6 + 0.4 * sin(t * (1.1 + h * 2.5) + h * 53.0);
    let star = smoothstep(0.065, 0.0, sd) * tw * smoothstep(0.18, 0.45, dist);
    col = col + vec3<f32>(0.78, 0.88, 1.0) * star * 0.65;
  }

  // Soft right-side vignette for crisp typographic legibility.
  let type_scrim = smoothstep(0.42, 0.95, uv.x);
  col = mix(col, col * 0.72, type_scrim);

  return vec4<f32>(col, 0.97);
}
`;

const ENV_SKY_WGSL = `
fn sky(d: vec3f) -> vec3f {
  let up = clamp(d.y * 0.5 + 0.5, 0.0, 1.0);
  let ground = vec3f(0.03, 0.04, 0.07);
  let horizon = vec3f(0.18, 0.28, 0.44);
  let zenith = vec3f(0.32, 0.52, 0.78);
  var col = mix(ground, horizon, smoothstep(0.25, 0.55, up));
  col = mix(col, zenith, smoothstep(0.52, 0.98, up));

  // Studio key softbox reflection (upper front-left) + warm brass kicker (lower right).
  let key_dir = normalize(vec3f(0.55, 0.70, 0.45));
  let rim_dir = normalize(vec3f(-0.75, 0.25, -0.55));
  let warm_dir = normalize(vec3f(0.40, -0.35, 0.70));
  let key_spot = pow(max(dot(d, key_dir), 0.0), 18.0) * 2.4;
  let rim_spot = pow(max(dot(d, rim_dir), 0.0), 14.0) * 1.6;
  let warm_spot = pow(max(dot(d, warm_dir), 0.0), 10.0) * 0.85;

  col = col + vec3f(1.0, 0.97, 0.92) * key_spot;
  col = col + vec3f(0.45, 0.82, 1.0) * rim_spot;
  col = col + vec3f(0.95, 0.74, 0.42) * warm_spot;
  return col;
}
`;

// Hydrogen-1 Plasma Nucleus WGSL surface hook.
// Domain-warped magnetic plasma filaments + sapphire Fresnel rim.
// params[0].xyz = world center, params[0].w = time phase; params[1].x = cpuLoad (0..1).
const CORE_WGSL = `
fn core_field(p: vec3f, t: f32) -> f32 {
  let warp = vec3f(
    fbm3(p * 2.2 + vec3f(t * 0.18, 0.0, -t * 0.12), 3),
    fbm3(p * 2.2 + vec3f(3.7, t * 0.22, 1.9), 3),
    fbm3(p * 2.2 + vec3f(-2.1, 4.3, t * 0.16), 3)
  );
  let q = p * 2.8 + warp * 0.85 + vec3f(0.0, -t * 0.28, 0.0);
  let f1 = fbm3(q, 4) * 0.5 + 0.5;
  let f2 = fbm3(q * 2.1 - warp * 0.5, 3) * 0.5 + 0.5;
  return clamp(f1 * 0.65 + f2 * 0.35, 0.0, 1.0);
}

fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let t = s.params[0].w;
  let load = clamp(s.params[1].x, 0.0, 1.0);
  let p = normalize(s.world_pos - s.params[0].xyz);

  let h = core_field(p, t);
  let lat_wave = 0.5 + 0.5 * sin(p.y * 10.0 + h * 6.5 - t * 1.1);
  let filament = pow(1.0 - abs(h - 0.52) * 2.0, 3.0);
  let fresnel = pow(1.0 - max(dot(normalize(s.normal), normalize(s.view_dir)), 0.0), 2.8);

  let abyss = srgb_to_linear(vec3f(0.03, 0.10, 0.28));
  let sapphire = srgb_to_linear(vec3f(0.08, 0.48, 0.86));
  let cyan_arc = srgb_to_linear(vec3f(0.32, 0.88, 0.98));
  let gold_spark = srgb_to_linear(vec3f(1.00, 0.88, 0.58));

  var col = mix(abyss, sapphire, smoothstep(0.18, 0.68, h));
  col = mix(col, cyan_arc, smoothstep(0.55, 0.92, filament * 0.85 + fresnel * 0.75));
  col = mix(col, gold_spark, smoothstep(0.76, 0.98, filament * lat_wave) * 0.65);

  o.albedo = col;
  o.roughness = 0.12;
  o.metalness = 0.18;
  o.emissive = col * (0.42 + 0.38 * load + 0.85 * fresnel + 0.45 * filament);

  let e = 0.005;
  let h0 = core_field(p, t);
  var g = vec3f(
    core_field(p + vec3f(e, 0.0, 0.0), t) - h0,
    core_field(p + vec3f(0.0, e, 0.0), t) - h0,
    core_field(p + vec3f(0.0, 0.0, e), t) - h0
  ) / e;
  g = g - p * dot(g, p);
  o.normal = normalize(s.normal - g * 0.045);
  return o;
}
`;

// Brushed champagne-brass WGSL micro-grain for the horological gimbals.
const BRASS_WGSL = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let grain = fbm3(s.world_pos * 28.0 * vec3f(1.0, 6.0, 1.0), 2);
  o.roughness = clamp(o.roughness + grain * 0.045, 0.10, 0.34);
  o.albedo = o.albedo * (0.96 + grain * 0.06);
  return o;
}
`;

function TelemetryItem({ label, value, accent }) {
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>
      <span
        style={{
          fontSize: 9,
          fontWeight: "semibold",
          letterSpacing: 1.4,
          color: "rgba(214, 226, 245, 0.48)",
          textShadow: "0 1px 2px rgba(0,0,0,0.85)",
        }}
      >
        {label}
      </span>
      <span
        style={{
          fontSize: 13,
          fontWeight: "semibold",
          color: accent || "#edf2fb",
          fontVariant: "tabular-nums",
          textShadow: "0 1px 3px rgba(0,0,0,0.85)",
        }}
      >
        {value}
      </span>
    </div>
  );
}

export default function HydrogenChronometer3D() {
  const time = useSource("system.time") || {};
  const cpu = useSource("system.cpu") || {};
  const mem = useSource("system.memory") || {};
  const gpu = useSource("system.gpu") || {};

  const [use24h, setUse24h] = usePersistedState("clock24h", true);
  const [orbit, setOrbit] = useState({ yaw: -22, pitch: 18 });

  const rawHour = Number(time.hour ?? 12);
  const rawMin = Number(time.minute ?? 0);
  const rawSec = Number(time.second ?? 0);
  const unixMs = Number(time.unixMs || Date.now());
  const smoothSec = rawSec + ((unixMs % 1000) / 1000);

  const cpuPct = Math.round(Number(cpu.usage ?? 0));
  const cpuNorm = Math.max(0, Math.min(1, cpuPct / 100));
  const coreCount = Math.round(Number(cpu.coreCount ?? 0));
  const memPct = Math.round(Number(mem.usagePercent ?? 0));
  const memUsedGb = Number(mem.usedGb ?? 0).toFixed(1);
  const vramUsedMb = Math.round(Number(gpu.vramUsedMb ?? 0));
  const vramBudgetMb = Math.round(Number(gpu.vramBudgetMb ?? 0));
  const thirdLabel = vramUsedMb > 0 ? "VRAM" : coreCount > 0 ? "CORES" : "MEM USED";
  const thirdValue =
    vramUsedMb > 0
      ? vramBudgetMb > 0
        ? `${vramUsedMb} MB`
        : `${vramUsedMb} MB`
      : coreCount > 0
        ? `${coreCount} CPU`
        : `${memUsedGb} GB`;

  const displayHourNum = use24h ? rawHour : (rawHour % 12 || 12);
  const hh = String(displayHourNum).padStart(2, "0");
  const mm = String(rawMin).padStart(2, "0");
  const ss = String(rawSec).padStart(2, "0");
  const ampm = rawHour >= 12 ? "PM" : "AM";
  const dateText = time.dateDisplay || "Hydrogen Observatory";

  const secAngleRad = (smoothSec / 60) * Math.PI * 2;
  const minAngleDeg = rawMin * 6 + smoothSec * 0.1;
  const hourAngleDeg = (rawHour % 12) * 30 + rawMin * 0.5;
  const phaseSec = (unixMs / 1000) % 3600;

  const gold = "#e8c47a";
  const cyan = "#67e8f9";
  const bone = "#f2f5fb";

  return (
    <div
      key="hydrogen-root"
      style={{
        width: W,
        height: H,
        position: "relative",
        borderRadius: 22,
        overflow: "hidden",
        borderWidth: 1,
        borderColor: "rgba(148, 197, 248, 0.20)",
        boxShadow: "0 18px 48px rgba(0, 0, 0, 0.48)",
      }}
    >
      <canvas3d
        key="hydrogen-stage"
        width={W - 2}
        height={H - 2}
        onDrag={(ev) => {
          const r = typeof ev.ratio === "number" ? ev.ratio : 0.5;
          setOrbit({
            yaw: Math.round((r - 0.5) * 180 - 22),
            pitch: Math.round((r - 0.5) * 44 + 18),
          });
        }}
        style={{ position: "absolute", top: 0, left: 0, borderRadius: 21 }}
        draw={(ctx) => {
          ctx.shader(BACKDROP_WGSL, {
            time: phaseSec,
            uniforms: [STAGE_CX / W, STAGE_CY / H, cpuNorm, 0],
          });

          ctx.environment({ wgsl: ENV_SKY_WGSL, intensity: 1.35 });
          ctx.toneMapping("neutral");
          ctx.exposure(1.05);
          ctx.bloom({ threshold: 1.05, strength: 0.36, radius: 0.44 });

          ctx.camera([0, 0.55, 5.4], [0, 0, 0], { fov: 36 });

          const center = ctx.pixelToWorld(STAGE_CX, STAGE_CY);
          const u = ctx.worldPerPixel();
          const R = 84 * u;

          // Physical lighting: warm solar key + cool cyan rim + glowing core point light.
          ctx.ambient("#7ea6d8", 0.32);
          ctx.light("directional", {
            position: [center[0] + 3.0, center[1] + 4.2, center[2] + 4.0],
            target: center,
            color: "#fff4e2",
            intensity: 3.1,
            castShadow: true,
            shadowMapSize: 2048,
            shadowBias: -0.0005,
            shadowRadius: 1.4,
          });
          ctx.light("directional", {
            position: [center[0] - 3.6, center[1] + 1.8, center[2] - 3.2],
            target: center,
            color: "#7dd3fc",
            intensity: 1.75,
          });
          ctx.light("point", {
            position: center,
            color: "#38bdf8",
            intensity: 4.2 + cpuNorm * 2.2,
            distance: 4.5,
            decay: 2,
          });

          ctx.group({ position: center, rotationDeg: [orbit.pitch, orbit.yaw, 0] }, () => {
            // 1. Outer Meridian Cradle Ring (brushed dark titanium) + Polar Trunnion Finials.
            ctx.torus({
              key: "meridian-ring",
              radius: R * 0.98,
              tube: R * 0.028,
              segments: 96,
              color: "#708299",
              metalness: 0.90,
              roughness: 0.22,
              castShadow: true,
              receiveShadow: true,
            });

            // Polar brass axle spindles & crown finial anchoring the armillary assembly.
            ctx.cylinder({
              position: [0, R * 0.85, 0],
              radius: R * 0.014,
              height: R * 0.26,
              segments: 24,
              color: "#ddb262",
              metalness: 0.94,
              roughness: 0.16,
              castShadow: true,
            });
            ctx.cylinder({
              position: [0, -R * 0.85, 0],
              radius: R * 0.014,
              height: R * 0.26,
              segments: 24,
              color: "#ddb262",
              metalness: 0.94,
              roughness: 0.16,
              castShadow: true,
            });
            ctx.octahedron({
              position: [0, R * 1.03, 0],
              scale: [R * 0.055, R * 0.085, R * 0.055],
              color: "#f4d58d",
              metalness: 0.96,
              roughness: 0.14,
            });
            ctx.cylinder({
              position: [0, -R * 1.01, 0],
              radius: R * 0.045,
              height: R * 0.04,
              segments: 32,
              color: "#64748b",
              metalness: 0.90,
              roughness: 0.22,
            });

            // 2. Equatorial Horological Chapter Ring (tilted into horizontal plane).
            ctx.group({ rotationDeg: [76, 0, 0] }, () => {
              ctx.torus({
                key: "chapter-ring",
                radius: R * 0.88,
                tube: R * 0.026,
                segments: 96,
                color: "#3b495e",
                metalness: 0.86,
                roughness: 0.24,
                receiveShadow: true,
              });

              // 60 instanced precision second/hour ticks around the chapter ring.
              const minorTicks = [];
              const majorTicks = [];
              for (let i = 0; i < 60; i++) {
                const a = (i / 60) * Math.PI * 2;
                const tx = Math.cos(a) * R * 0.88;
                const ty = Math.sin(a) * R * 0.88;
                if (i % 5 === 0) {
                  majorTicks.push({
                    position: [tx, ty, R * 0.029],
                    rotation: [0, 0, a],
                    scale: [R * 0.082, R * 0.022, R * 0.024],
                  });
                } else {
                  minorTicks.push({
                    position: [tx, ty, R * 0.025],
                    rotation: [0, 0, a],
                    scale: [R * 0.042, R * 0.011, R * 0.014],
                  });
                }
              }
              ctx.instances("box", minorTicks, {
                color: "#cbd5e1",
                metalness: 0.85,
                roughness: 0.25,
              });
              ctx.instances("box", majorTicks, {
                color: gold,
                metalness: 0.94,
                roughness: 0.16,
              });

              // Live sweeping second vernier pointer.
              const handAngle = Math.PI / 2 - secAngleRad;
              ctx.group({ rotation: [0, 0, handAngle] }, () => {
                ctx.box({
                  position: [R * 0.68, 0, R * 0.040],
                  scale: [R * 0.34, R * 0.018, R * 0.016],
                  color: "#f8fafc",
                  emissive: gold,
                  emissiveIntensity: 0.65,
                  metalness: 0.92,
                  roughness: 0.15,
                  castShadow: true,
                });
                ctx.sphere({
                  position: [R * 0.86, 0, R * 0.042],
                  radius: R * 0.028,
                  segments: 24,
                  color: "#fef3c7",
                  emissive: gold,
                  emissiveIntensity: 1.35,
                });
              });
            });

            // 3. Minute Champagne-Brass Gimbal Ring.
            ctx.group({ rotationDeg: [24, minAngleDeg * 0.5, 32] }, () => {
              ctx.torus({
                key: "brass-gimbal",
                radius: R * 0.72,
                tube: R * 0.022,
                segments: 96,
                color: "#ddb262",
                metalness: 0.93,
                roughness: 0.18,
                castShadow: true,
                receiveShadow: true,
                wgsl: BRASS_WGSL,
              });

              // Four cardinal brass bearing caps on the gimbal.
              const caps = [0, 1, 2, 3].map((k) => {
                const a = (k * Math.PI) / 2;
                return {
                  position: [Math.cos(a) * R * 0.72, Math.sin(a) * R * 0.72, 0],
                  scale: R * 0.068,
                };
              });
              ctx.instances("octahedron", caps, {
                color: "#f4d58d",
                metalness: 0.95,
                roughness: 0.15,
              });
            });

            // 4. Hour Cobalt-Titanium Inner Gimbal.
            ctx.group({ rotationDeg: [-38, hourAngleDeg, -22] }, () => {
              ctx.torus({
                key: "cobalt-gimbal",
                radius: R * 0.56,
                tube: R * 0.017,
                segments: 84,
                color: "#5b8cc7",
                metalness: 0.86,
                roughness: 0.22,
                castShadow: true,
                receiveShadow: true,
              });
            });

            // 5. Hydrogen-1 Electron Orbital Track + Live Electron & Wake Trail.
            ctx.group({ rotationDeg: [54.7, 18, -28] }, () => {
              const orbitR = R * 0.64;
              ctx.torus({
                key: "electron-track",
                radius: orbitR,
                tube: R * 0.008,
                segments: 96,
                color: "#38bdf8",
                emissive: "#0284c7",
                emissiveIntensity: 0.85,
                metalness: 0.4,
                roughness: 0.25,
              });

              const eAngle = secAngleRad * (1 + cpuNorm * 0.5);
              const ex = Math.cos(eAngle) * orbitR;
              const ey = Math.sin(eAngle) * orbitR;
              ctx.sphere({
                key: "electron",
                position: [ex, ey, 0],
                radius: R * 0.044,
                segments: 32,
                color: "#e0f7ff",
                emissive: "#38bdf8",
                emissiveIntensity: 1.75,
              });

              // Instanced electron wake trail beads.
              const wake = [];
              for (let i = 1; i <= 14; i++) {
                const wa = eAngle - i * 0.11;
                const s = R * 0.028 * (1 - i / 15.5);
                wake.push({
                  position: [Math.cos(wa) * orbitR, Math.sin(wa) * orbitR, 0],
                  scale: s,
                });
              }
              ctx.instances("sphere", wake, {
                color: "#7dd3fc",
                emissive: "#0ea5e9",
                emissiveIntensity: 1.15,
              });
            });

            // 6. Hydrogen-1 Proton Nucleus (Custom WGSL Surface Hook) + Containment Cage.
            ctx.sphere({
              key: "hydrogen-nucleus",
              position: [0, 0, 0],
              radius: R * 0.28,
              segments: 96,
              castShadow: true,
              material: {
                wgsl: CORE_WGSL,
                uniforms: [center[0], center[1], center[2], phaseSec, cpuNorm, 0, 0, 0],
              },
            });

            // Twin counter-tilted octahedral brass/glass containment rings around the nucleus.
            ctx.torus({
              radius: R * 0.37,
              tube: R * 0.012,
              rotationDeg: [45, phaseSec * 12, 0],
              segments: 64,
              color: "#e8c47a",
              metalness: 0.94,
              roughness: 0.16,
              castShadow: true,
            });
            ctx.torus({
              radius: R * 0.37,
              tube: R * 0.012,
              rotationDeg: [-45, -phaseSec * 9, 90],
              segments: 64,
              color: "#94a3b8",
              metalness: 0.9,
              roughness: 0.22,
              castShadow: true,
            });

            // 7. Instanced orbital field motes around the outer sphere.
            const motes = [];
            for (let i = 0; i < 28; i++) {
              const phi = i * 2.39996;
              const cosT = 1 - (2 * (i + 0.5)) / 28;
              const sinT = Math.sqrt(Math.max(0, 1 - cosT * cosT));
              const rad = R * (1.06 + (i % 3) * 0.07);
              motes.push({
                position: [
                  Math.cos(phi) * sinT * rad,
                  cosT * rad,
                  Math.sin(phi) * sinT * rad,
                ],
                rotation: [i * 0.4, i * 0.7, 0],
                scale: R * (i % 4 === 0 ? 0.024 : 0.015),
              });
            }
            ctx.instances("octahedron", motes, {
              color: "#bae6fd",
              emissive: "#38bdf8",
              emissiveIntensity: 1.05,
              metalness: 0.6,
              roughness: 0.2,
            });
          });
        }}
      />

      {/* Right-Column Frameless Horological Telemetry Overlay */}
      <div
        key="hydrogen-hud"
        style={{
          position: "absolute",
          top: 0,
          left: 0,
          width: W - 2,
          height: H - 2,
          display: "flex",
          flexDirection: "row",
          padding: [20, 22, 18, 0],
        }}
      >
        {/* Left drag hit-zone spacer over the 3D instrument */}
        <div style={{ width: 244, flexShrink: 0 }} />

        <div style={{ display: "flex", flexDirection: "column", justifyContent: "space-between", flexGrow: 1 }}>
          {/* Top bar: Designation + 12H/24H toggle */}
          <div style={{ display: "flex", flexDirection: "row", justifyContent: "space-between", alignItems: "center" }}>
            <span
              style={{
                fontSize: 10,
                fontWeight: "bold",
                letterSpacing: 1.8,
                color: gold,
                textShadow: "0 1px 3px rgba(0,0,0,0.85)",
              }}
            >
              H₁ · CHRONOMETER
            </span>
            <div
              key="format-toggle"
              onClick={() => setUse24h(!use24h)}
              style={{
                display: "flex",
                alignItems: "center",
                padding: [2, 8],
                borderRadius: 9,
                borderWidth: 1,
                borderColor: "rgba(125, 211, 252, 0.30)",
                background: "rgba(15, 23, 42, 0.45)",
                _hover: { background: "rgba(56, 189, 248, 0.18)", borderColor: "rgba(125, 211, 252, 0.65)" },
                _active: { opacity: 0.72 },
              }}
            >
              <span
                style={{
                  fontSize: 9,
                  fontWeight: "semibold",
                  letterSpacing: 1.1,
                  color: bone,
                }}
              >
                {use24h ? "24H" : `12H · ${ampm}`}
              </span>
            </div>
          </div>

          {/* Center Monumental Time Readout */}
          <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
            <div style={{ display: "flex", flexDirection: "row", alignItems: "flex-end", gap: 2 }}>
              <span
                style={{
                  fontFamily: "Segoe UI Variable Display",
                  fontSize: 44,
                  fontWeight: "light",
                  letterSpacing: -1.5,
                  lineHeight: 1.0,
                  color: bone,
                  fontVariant: "tabular-nums",
                  textShadow: "0 2px 6px rgba(0,0,0,0.85)",
                }}
              >
                {`${hh}:${mm}`}
              </span>
              <span
                style={{
                  fontFamily: "Segoe UI Variable Display",
                  fontSize: 18,
                  fontWeight: "normal",
                  color: cyan,
                  fontVariant: "tabular-nums",
                  paddingBottom: 6,
                  textShadow: "0 1px 4px rgba(0,0,0,0.85)",
                }}
              >
                {`:${ss}`}
              </span>
            </div>
            <span
              style={{
                fontSize: 11.5,
                color: "rgba(226, 232, 240, 0.70)",
                maxLines: 1,
                textShadow: "0 1px 3px rgba(0,0,0,0.85)",
              }}
            >
              {dateText}
            </span>
          </div>

          {/* Precision Second-Phase Progress Scale + Telemetry Footer */}
          <div style={{ display: "flex", flexDirection: "column", gap: 9 }}>
            <canvas
              key="sec-phase-bar"
              width={212}
              height={12}
              draw={(ctx) => {
                const y = 6;
                const w = 212;
                const frac = Math.max(0.02, Math.min(1, smoothSec / 60));
                ctx.roundRect(0, y - 1.5, w, 3, 1.5, { fill: "rgba(226, 232, 240, 0.12)" });
                ctx.roundRect(0, y - 1.5, Math.max(4, w * frac), 3, 1.5, { fill: "rgba(103, 232, 249, 0.65)" });
                for (let t = 1; t < 4; t++) {
                  ctx.line((w * t) / 4, y - 3, (w * t) / 4, y + 3, { stroke: "rgba(255,255,255,0.18)", width: 1 });
                }
                const mx = Math.min(w - 4, Math.max(4, w * frac));
                ctx.radialGlow(mx, y, 10, 5, { inner: "rgba(103, 232, 249, 0.55)", outer: "rgba(103, 232, 249, 0)" });
                ctx.circle(mx, y, 3.5, { fill: gold, stroke: "#09111f", strokeWidth: 1.5 });
              }}
            />

            <div style={{ display: "flex", flexDirection: "row", justifyContent: "space-between" }}>
              <TelemetryItem label="CPU" value={`${cpuPct}%`} accent={cpuPct > 75 ? gold : bone} />
              <TelemetryItem label="MEMORY" value={`${memPct}%`} />
              <TelemetryItem label={thirdLabel} value={thirdValue} accent={cyan} />
            </div>

            <div style={{ display: "flex", flexDirection: "row", justifyContent: "space-between", alignItems: "center" }}>
              <span style={{ fontSize: 8.5, letterSpacing: 1.1, color: "rgba(214, 226, 245, 0.36)" }}>
                DRAG STAGE TO ORBIT
              </span>
              <span
                style={{
                  fontSize: 8.5,
                  letterSpacing: 1.0,
                  color: "rgba(214, 226, 245, 0.45)",
                  fontVariant: "tabular-nums",
                }}
              >
                {`${orbit.yaw}° / ${orbit.pitch}°`}
              </span>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
