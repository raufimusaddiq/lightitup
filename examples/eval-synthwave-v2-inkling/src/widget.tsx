const BG_WGSL = `
@fragment fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
  let w = u.resolution_time.x;
  let h = u.resolution_time.y;
  let time = u.resolution_time.z;
  let aspect = u.resolution_time.w;
  let palette = u.params0.x;
  let cornerR = u.params0.y;

  var skyTop = vec3<f32>(0.045, 0.018, 0.115);
  var skyMid = vec3<f32>(0.300, 0.068, 0.420);
  var horizon = vec3<f32>(1.000, 0.500, 0.235);
  var sun = vec3<f32>(1.000, 0.760, 0.300);
  var grid = vec3<f32>(1.000, 0.270, 0.760);
  if (palette > 0.5 && palette < 1.5) {
    skyTop = vec3<f32>(0.015, 0.028, 0.125);
    skyMid = vec3<f32>(0.060, 0.215, 0.360);
    horizon = vec3<f32>(0.140, 0.820, 0.780);
    sun = vec3<f32>(0.460, 0.960, 0.890);
    grid = vec3<f32>(0.220, 0.940, 0.800);
  } else if (palette > 1.5) {
    skyTop = vec3<f32>(0.055, 0.042, 0.090);
    skyMid = vec3<f32>(0.410, 0.150, 0.120);
    horizon = vec3<f32>(0.980, 0.600, 0.150);
    sun = vec3<f32>(0.990, 0.830, 0.380);
    grid = vec3<f32>(1.000, 0.690, 0.270);
  }

  let px = (in.ndc.x * 0.5 + 0.5) * w;
  let py = (0.5 - in.ndc.y * 0.5) * h;
  let q = abs(vec2(px, py) - vec2(w * 0.5, h * 0.5)) - vec2(w * 0.5 - cornerR, h * 0.5 - cornerR);
  let d = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - cornerR;
  let alpha = 1.0 - smoothstep(-1.5, 1.5, d);
  if (alpha <= 0.01) {
    return vec4<f32>(0.0, 0.0, 0.0, 0.0);
  }

  let ndc = in.ndc;
  let horizonY = 0.12;

  var col = mix(horizon, skyMid, smoothstep(horizonY, horizonY + 0.32, ndc.y));
  col = mix(col, skyTop, smoothstep(horizonY + 0.28, 0.92, ndc.y));

  let cellId = floor(vec2((ndc.x + 1.2) * 6.0, ndc.y * 9.0 + 1.4));
  let star = fract(sin(dot(cellId, vec2<f32>(127.1, 311.7))) * 43758.5453);
  let starPos = fract(vec2((ndc.x + 1.2) * 6.0, ndc.y * 9.0 + 1.4));
  let starOffset = vec2(fract(star * 4.0), fract(star * 9.0));
  let starDot = 1.0 - smoothstep(0.03, 0.10, length(starPos - starOffset));
  let tw = 0.55 + 0.45 * sin(time * 1.7 + star * 37.0);
  let starMask = step(0.82, star) * smoothstep(horizonY + 0.06, 0.5, ndc.y);
  col += vec3<f32>(0.92, 0.92, 1.0) * starDot * starMask * tw * 0.85;

  let sPos = vec2(0.0, 0.33);
  let sd = distance(vec2(ndc.x * aspect, ndc.y), vec2(sPos.x * aspect, sPos.y));
  let sunR = 0.20;
  let sunMask = 1.0 - smoothstep(sunR - 0.02, sunR, sd);
  let below = smoothstep(sPos.y - 0.02, sPos.y - 0.10, ndc.y);
  let band = fract(ndc.y * 22.0 - time * 0.35);
  let slit = mix(1.0, smoothstep(0.28, 0.34, band), below);
  let sunCol = mix(sun, horizon * 0.95, clamp((sPos.y - ndc.y) * 1.8, 0.0, 1.0));
  col = mix(col, sunCol, sunMask * slit);
  col += horizon * exp(-sd * 4.5) * 0.28;

  col += horizon * exp(-abs(ndc.y - horizonY) * 16.0) * 0.35;

  let groundMask = 1.0 - smoothstep(horizonY - 0.01, horizonY + 0.01, ndc.y);
  let ground = vec3<f32>(0.055, 0.020, 0.080);
  col = mix(col, ground, groundMask);

  let bottom = 1.0 - smoothstep(-0.80, -0.20, ndc.y);
  col *= 1.0 - 0.38 * bottom;

  let vg = smoothstep(1.05, 0.25, length(vec2(ndc.x, ndc.y)));
  col *= 0.72 + 0.28 * vg;

  let stroke = 1.0 - smoothstep(1.0, 2.4, abs(d));
  col += grid * stroke * 0.55;

  return vec4<f32>(col, alpha);
}
`;

const ENV_WGSL = `
fn sky(dir: vec3f) -> vec3f {
  let t = clamp(dir.y * 0.5 + 0.5, 0.0, 1.0);
  return mix(vec3<f32>(0.420, 0.110, 0.430), vec3<f32>(0.030, 0.020, 0.090), pow(t, 0.60));
}
`;

const FLOOR_WGSL = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let w = s.world_pos;
  let t = s.time;
  let c = w.x * 1.05;
  let d = abs(fract(c + 0.5) - 0.5);
  let wdx = fwidth(c) * 1.6 + 0.012;
  let lineX = 1.0 - smoothstep(0.0, wdx, d);
  let c2 = w.z * 1.05 - t * 1.35;
  let d2 = abs(fract(c2 + 0.5) - 0.5);
  let wdz = fwidth(c2) * 1.6 + 0.012;
  let lineZ = 1.0 - smoothstep(0.0, wdz, d2);
  let grid = max(lineX, lineZ);
  let hue = 0.5 + 0.5 * sin(w.x * 0.22);
  let gridCol = mix(vec3<f32>(1.0, 0.28, 0.75), vec3<f32>(0.10, 0.95, 0.85), hue);
  let fade = smoothstep(-7.5, -0.6, w.z);
  let glow = grid * fade;
  o.emissive = gridCol * glow * 1.35;
  o.albedo = vec3<f32>(0.10, 0.035, 0.16);
  o.roughness = 0.42;
  o.metalness = 0.30;
  return o;
}
`;

export default function SynthwaveAthena() {
  const time = useSource("system.time");
  const fft = useSource("audio.fft");
  const [palette, setPalette] = useState(0);
  const [muted, setMuted] = useState(false);
  const toggleMute = useAction("toggle_mute");

  const bands = (fft && Array.isArray(fft.bands)) ? fft.bands : [];

  return (
    <div style={{ position: "relative", width: 400, height: 540 }}>
      <canvas3d
        width={400}
        height={540}
        style={{ position: "absolute", top: 0, left: 0, width: 400, height: 540 }}
        draw={(ctx) => {
          ctx.clear(null);
          ctx.camera([0, 0.55, 4.70], [0, -0.02, 0], { fov: 38 });
          ctx.shader(BG_WGSL, { uniforms: [palette, 26.0] });
          ctx.environment({ wgsl: ENV_WGSL, intensity: 0.85 });
          ctx.ambient("#3b2a66", 0.45);
          ctx.light("directional", { position: [2.6, 3.6, 2.6], intensity: 3.2, color: "#ffd9b0", castShadow: true, shadowMapSize: 2048 });
          ctx.light("directional", { position: [-3.2, 1.4, -2.4], intensity: 2.1, color: "#22d3ee" });
          ctx.exposure(1.25);
          ctx.bloom({ threshold: 0.82, strength: 0.50, radius: 0.60 });

          // floor with neon perspective grid
          ctx.plane({
            position: [0, -1.19, 0],
            rotation: [-Math.PI / 2, 0, 0],
            width: 14,
            height: 14,
            receiveShadow: true,
            color: "#180b26",
            roughness: 0.5,
            metalness: 0.10,
            wgsl: FLOOR_WGSL,
          });

          // pedestal (greek plinth)
          ctx.lathe(
            [
              [0.00, -1.18], [0.88, -1.18], [0.88, -1.02], [0.76, -0.92], [0.72, -0.80], [0.68, -0.70],
            ],
            { color: "#352653", roughness: 0.50, metalness: 0.16, capBottom: true, capTop: false },
          );
          // top collar ring on the pedestal
          ctx.torus({
            position: [0, -0.70, 0], rotation: [Math.PI / 2, 0, 0],
            radius: 0.672, tube: 0.028, color: "#d4af37",
            metalness: 0.95, roughness: 0.25, emissive: "#aa7a1a", emissiveIntensity: 0.40,
          });

          // gold base trim
          ctx.torus({
            position: [0, -1.14, 0], rotation: [Math.PI / 2, 0, 0],
            radius: 0.855, tube: 0.028, color: "#d4af37",
            metalness: 0.98, roughness: 0.22, emissive: "#aa7a1a", emissiveIntensity: 0.5,
          });

          // neck
          ctx.lathe(
            [
              [0.15, -0.76], [0.15, -0.26],
            ],
            { color: "#e9e4d8", roughness: 0.60, metalness: 0.04, capBottom: true, capTop: true },
          );

          // head (turned slightly to her right)
          ctx.group({ rotation: [0, 0.34, 0] }, () => {
            const R = [
              [-0.30, 0.245, 0.225],
              [-0.24, 0.285, 0.255],
              [-0.16, 0.310, 0.280],
              [-0.06, 0.325, 0.295],
              [+0.08, 0.350, 0.315],
              [+0.20, 0.340, 0.305],
              [+0.32, 0.325, 0.295],
              [+0.44, 0.320, 0.290],
              [+0.56, 0.305, 0.278],
              [+0.68, 0.270, 0.250],
              [+0.78, 0.220, 0.205],
              [+0.86, 0.155, 0.145],
              [+0.90, 0.060, 0.055],
            ];
            const SEG = 24;
            const rings = [];
            for (let i = 0; i < R.length; i++) {
              const y = R[i][0], a = R[i][1], b = R[i][2];
              const ring = [];
              for (let j = 0; j < SEG; j++) {
                const t = (j / SEG) * Math.PI * 2;
                ring.push([Math.cos(t) * a, y, Math.sin(t) * b]);
              }
              rings.push(ring);
            }
            ctx.loft(rings, { color: "#e9e4d8", roughness: 0.58, metalness: 0.05, capBottom: true, capTop: false, castShadow: true });

            // jaw bulge
            ctx.sphere({ position: [0, -0.15, 0.03], radius: 0.5, scale: [0.32, 0.22, 0.30], color: "#e9e4d8", roughness: 0.58, metalness: 0.05 });

            // chin nub
            ctx.sphere({ position: [0, -0.30, 0.10], radius: 0.5, scale: [0.40, 0.18, 0.22], color: "#e9e4d8", roughness: 0.58, metalness: 0.05 });

            // nose
            ctx.cone({ position: [0, 0.10, 0.26], rotation: [Math.PI / 2, 0, 0], radius: 0.5, scale: [0.24, 1, 0.24], height: 0.30, color: "#e9e4d8", roughness: 0.58, metalness: 0.05 });

            // ears
            ctx.sphere({ position: [0.33, 0.06, 0.0], radius: 0.5, scale: [0.18, 0.26, 0.14], color: "#e9e4d8", roughness: 0.60, metalness: 0.04 });
            ctx.sphere({ position: [-0.33, 0.06, 0.0], radius: 0.5, scale: [0.18, 0.26, 0.14], color: "#e9e4d8", roughness: 0.60, metalness: 0.04 });

            // laurel wreath (gold band around the crown)
            ctx.torus({
              position: [0, 0.66, 0], rotation: [Math.PI / 2, 0, 0],
              radius: 0.235, tube: 0.040, scale: [1.0, 0.92, 1.6],
              color: "#d4af37", metalness: 0.95, roughness: 0.24,
              emissive: "#b8860b", emissiveIntensity: 0.30,
            });

            // neon visor band across the eyes
            ctx.torus({
              position: [0, 0.26, 0.03], rotation: [Math.PI / 2, 0, 0],
              radius: 0.295, tube: 0.058, scale: [1.0, 0.86, 1.20],
              color: "#0b1220", emissive: "#38e0f8", emissiveIntensity: 1.9,
              metalness: 0.25, roughness: 0.32,
            });
          });
        }}
      />

      <div style={{ position: "absolute", top: 14, left: 18, fontSize: 10, letterSpacing: 4, color: "#7dd3fc", textShadow: "0 1px 2px rgba(0,0,0,0.8)", fontFamily: "Georgia" }}>
        ATHENA · EST. 1984
      </div>

      <div style={{ position: "absolute", top: 14, right: 14, display: "flex", flexDirection: "column", gap: 6, alignItems: "flex-end" }}>
        <div
          onClick={() => setPalette((p) => (p + 1) % 3)}
          style={{ padding: "6px 11px", borderRadius: 12, background: "rgba(10,5,24,0.55)", borderWidth: 1, borderColor: "rgba(103,232,249,0.40)", fontSize: 9, letterSpacing: 2, color: "#a5f3fc", fontFamily: "Consolas" }}
        >
          PALETTE {palette + 1}/3
        </div>
        <div
          onClick={() => { setMuted((m) => !m); toggleMute(); }}
          style={{ padding: "6px 11px", borderRadius: 12, background: "rgba(10,5,24,0.55)", borderWidth: 1, borderColor: "rgba(244,114,182,0.35)", fontSize: 9, letterSpacing: 2, color: "#f9a8d4", fontFamily: "Consolas" }}
        >
          {muted ? "MUTED" : "SOUND"}
        </div>
      </div>

      <div style={{ position: "absolute", left: 0, right: 0, bottom: 22, display: "flex", flexDirection: "column", alignItems: "center", gap: 3 }}>
        <div style={{ fontSize: 10, letterSpacing: 3, color: "#f0abfc", textShadow: "0 1px 4px rgba(0,0,0,0.85)", fontFamily: "Consolas" }}>
          {time.dateDisplay}
        </div>
        <div style={{ fontSize: 42, fontFamily: "Consolas", fontVariant: "tabular-nums", color: "#f0feff", letterSpacing: 3, lineHeight: 1, textShadow: "0 2px 12px rgba(34,211,238,0.6), 0 1px 2px rgba(0,0,0,0.9)" }}>
          {time.timeHms}
        </div>
        <div style={{ display: "flex", gap: 3, height: 22, alignItems: "flex-end", marginTop: 6 }}>
          {bands.map((b, i) => {
            const hgt = Math.max(2, Math.round((b || 0) * 22));
            const col = i % 2 === 0 ? "#22d3ee" : "#f472b6";
            return <div key={i} style={{ width: 4, height: hgt, borderRadius: 2, background: col }} />;
          })}
        </div>
      </div>
    </div>
  );
}
