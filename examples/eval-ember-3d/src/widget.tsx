// Ember Core: a miniature furnace hearth — glowing embers float inside a ring.
// Metal torus = forge rim, draft light, pulsing emissive cores, drifting ash sparkles.
// CPU load stokes the fire.
// WGSL hook makes embers crackle with moving noise.

const SURFACE = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  // crack color: burning crevices darker/oranger
  let t = s.params[0].x;
  let n = fbm3(s.world_pos * 2.3 + vec3f(t * 0.2, 0.0, 0.0), 4);
  let crack = smoothstep(0.35, 0.78, n);
  let coal = srgb_to_linear(vec3f(0.11, 0.07, 0.06));
  let hot = srgb_to_linear(vec3f(1.0, 0.35, 0.05));
  o.albedo = mix(hot * 0.7, coal, crack);
  o.emissive = mix(vec3f(1.0, 0.25, 0.03) * 1.6, vec3f(0.0), crack);
  // slight warble
  let e = 0.003;
  var g = vec3f(
    fbm3((s.world_pos + vec3f(e,0.0,0.0))*2.3, 2) - fbm3((s.world_pos)*2.3, 2),
    fbm3((s.world_pos + vec3f(0.0,e,0.0))*2.3, 2) - fbm3((s.world_pos)*2.3, 2),
    fbm3((s.world_pos + vec3f(0.0,0.0,e))*2.3, 2) - fbm3((s.world_pos)*2.3, 2)
  ) / e;
  o.normal = normalize(s.normal + g * 0.12);
  o.roughness = 0.85;
  o.metalness = 0.0;
  return o;
}
`;

export default function EmberCore() {
  const time = useSource("system.time") as any || {};
  const cpu = useSource("system.cpu") as any || {};
  const [phase, setPhase] = useState(0);

  const ms = Number(time.unixMs || Date.now());
  const sec = Number(time.second || 0);
  const cpuU = Math.min(100, Math.max(0, Number(cpu.usage || 27)));
  // phase for slow rotation
  const yaw = (ms / 8000) % (Math.PI * 2);
  const stoke = 0.5 + cpuU / 140; // 0.5..1.2 intensity

  // build amber ember instances – seeded ring
  const embers: any[] = [];
  const N = 14;
  for (let i = 0; i < N; i++) {
    const a = (i / N) * Math.PI * 2 + ms * 0.00025 * (0.7 + i * 0.03);
    const r = 0.85 + Math.sin(i * 1.7 + ms * 0.0008) * 0.22;
    const y = Math.sin(i * 2.3 + ms * 0.0011) * 0.35 - 0.12;
    const s = 0.18 + Math.sin(i * 3.1) * 0.05 + (Math.sin(ms * 0.003 + i) * 0.02);
    embers.push({
      position: [Math.cos(a) * r, y, Math.sin(a) * r] as any,
      rotation: [a * 0.5, ms * 0.0006 + i, 0.15] as any,
      scale: Math.max(0.12, s * stoke),
      color: i % 3 == 0 ? "#ff8c1a" : i % 3 == 1 ? "#ff3b1f" : "#ffd23f",
    });
  }
  // tiny ash floaters
  const ash: any[] = [];
  for (let i = 0; i < 18; i++) {
    const tt = (ms * 0.0002 + i * 0.41) % 1;
    const fy = tt * 1.9 - 0.8;
    const fx = Math.sin(i * 1.9 + ms * 0.0004) * 0.95;
    const fz = Math.cos(i * 2.7 + ms * 0.0003) * 0.95;
    ash.push({
      position: [fx, fy, fz] as any,
      scale: 0.02 + (i % 4) * 0.008,
      color: i % 2 ? "#ffbb66" : "#ffe0a0",
    });
  }

  return (
    <div
      key="ember-root"
      style={{
        width: 400,
        height: 260,
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        gap: 14,
        padding: 14,
        borderRadius: 20,
        background: "rgba(14,11,10,0.78)",
        borderWidth: 1,
        borderColor: "rgba(255,139,26,0.18)",
        boxShadow: "0 14px 36px rgba(0,0,0,0.5)",
      }}
    >
      <canvas3d
        key="ember-stage"
        width={216}
        height={216}
        style={{
          borderRadius: 16,
          background: "rgba(255,255,255,0.03)",
          borderWidth: 1,
          borderColor: "rgba(255,255,255,0.06)",
        }}
        draw={(ctx) => {
          ctx.clear(null);
          ctx.bloom({ threshold: 0.85, strength: 0.85, radius: 0.65 });
          ctx.toneMapping("aces");
          ctx.exposure(1.15);
          // warm, dark studio – embers provide most light
          ctx.environment({
            wgsl: "fn sky(d: vec3f) -> vec3f { let t = clamp(d.y*0.5+0.5,0.0,1.0); return mix(vec3f(0.02,0.015,0.012), vec3f(0.18,0.09,0.04), t) * 0.6; }",
            intensity: 0.6,
          });
          ctx.ambient("#27170e", 0.55 + stoke * 0.25);
          ctx.camera([0.2, 1.35, 3.2], [0, -0.05, 0], { fov: 38 });
          // key directional from below-front
          ctx.light("point", {
            position: [0, -0.9, 0.6],
            color: "#ff6a1a",
            intensity: 22 * stoke,
            distance: 6,
            decay: 2,
          });
          ctx.light("point", {
            position: [-1.2, 0.6, 1.0],
            color: "#ff7a26",
            intensity: 7 * stoke,
            distance: 5,
          });
          ctx.light("directional", {
            position: [2.5, 2.0, 2.0],
            target: [0, 0, 0],
            color: "#ffd6a6",
            intensity: 0.9,
          });

          // forge rim
          ctx.torus({
            rotationDeg: [78, yaw * 8, 0],
            scale: [2.15, 2.15, 0.42],
            color: "#2a1d15",
            metalness: 0.35,
            roughness: 0.78,
            segments: 96,
            tube: 0.12,
          });
          ctx.torus({
            rotationDeg: [78, yaw * 8, 0],
            scale: [2.08, 2.08, 0.40],
            color: "#ff8c1a",
            emissive: "#ff4411",
            emissiveIntensity: 0.28 * stoke,
            metalness: 0.4,
            roughness: 0.45,
            segments: 64,
            tube: 0.05,
          });

          // large central coal with WGSL crackle
          ctx.icosphere({
            key: "coal",
            position: [0, -0.18, 0],
            scale: 0.72 * (0.9 + stoke * 0.18),
            rotation: [yaw * 0.3, yaw * 0.6, 0],
            segments: 3,
            material: { wgsl: SURFACE, uniforms: [sec + ms * 0.0001, 0, 0, 0] },
          });

          // secondary coal
          ctx.icosphere({
            position: [0.42, -0.05, 0.28],
            scale: 0.38,
            rotation: [yaw * -0.2, yaw * 0.4 + 1.2, 0.4],
            color: "#201410",
            emissive: "#ff5a16",
            emissiveIntensity: 0.7 * stoke,
            roughness: 0.8,
            metalness: 0.05,
            segments: 2,
          });

          // ember field
          ctx.instances("icosphere", embers, {
            emissive: "#ff6611",
            emissiveIntensity: 1.3 * stoke,
            roughness: 0.4,
            metalness: 0.0,
            segments: 1,
          });

          // ash sparkles — tiny glowing spheres with additive-ish glow via bloom
          ctx.instances(
            "sphere",
            ash,
            {
              emissive: "#ffbb77",
              emissiveIntensity: 1.8,
              roughness: 1,
              metalness: 0,
            }
          );
        }}
      />

      <div style={{ display: "flex", flexDirection: "column", justifyContent: "space-between", height: 216, flexGrow: 1 }}>
        <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
          <span style={{ fontSize: 9, fontWeight: "bold", letterSpacing: 2.0, color: "#ff8c1a" }}>
            EMBER · CORE
          </span>
          <span style={{ fontSize: 28, fontWeight: "semibold", color: "#fff6ed", fontVariant: "tabular-nums", lineHeight: 1.0 }}>
            {time.timeHms || "00:00:00"}
          </span>
          <span style={{ fontSize: 10, color: "rgba(255,246,237,0.5)" }}>
            {(time.dateDisplay as any) || ""}
          </span>
        </div>

        <canvas
          key="heat-bars"
          width={150}
          height={56}
          draw={(ctx) => {
            const bars = 10;
            const vals: number[] = [];
            for (let i = 0; i < bars; i++) {
              const phase = (ms * 0.001 + i * 0.45) % 3;
              vals.push(
                0.25 +
                Math.sin(ms * 0.002 + i * 1.1) * 0.15 +
                (cpuU / 100) * (0.55 - i * 0.03) +
                Math.max(0, 1 - Math.abs(phase - 1.5)) * 0.12
              );
            }
            ctx.bars(0, 8, 150, 20, vals, { fill: "#ff7a26", gap: 3, radius: 3 });
            ctx.text(0, 42, `CPU  ${Math.round(cpuU)}%  •  stoked  ×${stoke.toFixed(2)}`, {
              color: "rgba(255,246,237,0.62)",
              size: 10,
            });
          }}
        />

        <div style={{ display: "flex", flexDirection: "row", gap: 6 }}>
          <div
            key="stoke-btn"
            onClick={() => setPhase((p) => (p + 1) % 3)}
            style={{
              display: "flex",
              alignItems: "center",
              justifyContent: "center",
              padding: [4, 10],
              borderRadius: 10,
              background: "rgba(255,140,26,0.14)",
              borderWidth: 1,
              borderColor: "rgba(255,140,26,0.32)",
              _hover: { background: "rgba(255,140,26,0.26)", borderColor: "rgba(255,140,26,0.6)" },
              _active: { opacity: 0.7 },
            }}
          >
            <span style={{ fontSize: 9, fontWeight: "semibold", letterSpacing: 1, color: "#ffbb77" }}>
              {phase == 0 ? "KINDLED" : phase == 1 ? "STOKED" : "WHITE-HOT"}
            </span>
          </div>
        </div>
      </div>
    </div>
  );
}
