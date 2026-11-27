// Lunar Observatory: today's real moon phase, computed from the clock alone.
// A lit 3D sphere (sun direction = lunation angle) floats over a WGSL star sky.

const SYNODIC_DAYS = 29.530588853;
const REF_NEW_MOON_MS = 947182440000; // 2000-01-06 18:14 UTC new moon
const DAY_MS = 86400000;

const W = 440;
const H = 232;
// Camera at z=6, fov 30° -> visible half-height 1.608 world units.
const HALF_H = 6 * Math.tan((15 * Math.PI) / 180);
const HALF_W = HALF_H * (W / H);
const MOON_PX_X = 104;
const MOON_X = ((MOON_PX_X - W / 2) / (W / 2)) * HALF_W;
const MOON_R_UV = 1 / HALF_H / 2; // moon radius as a fraction of height

const SKY_WGSL = `
fn hash21(p: vec2<f32>) -> f32 {
  var q = fract(p * vec2<f32>(123.34, 456.21));
  q = q + dot(q, q + 45.32);
  return fract(q.x * q.y);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
  let uv = in.uv;
  let t = u.resolution_time.z;
  let aspect = u.resolution_time.w;
  let moon = u.params0.xy;
  let illum = u.params0.z;
  let moon_r = u.params0.w;

  // Deep ink sky, a touch warmer toward the horizon.
  let top = vec3<f32>(0.027, 0.035, 0.070);
  let bottom = vec3<f32>(0.070, 0.085, 0.140);
  var col = mix(top, bottom, smoothstep(0.0, 1.0, uv.y));

  let dv = (uv - moon) * vec2<f32>(aspect, 1.0);
  let d = length(dv);

  // Star field: one candidate per cell, sparse, twinkling, hidden behind the halo.
  let grid = uv * vec2<f32>(aspect, 1.0) * 46.0;
  let cell = floor(grid);
  let h = hash21(cell);
  if (h > 0.90) {
    let jitter = vec2<f32>(hash21(cell + 7.1), hash21(cell + 3.7)) - 0.5;
    let sd = length(fract(grid) - 0.5 - jitter * 0.6);
    let tw = 0.55 + 0.45 * sin(t * (1.3 + h * 3.0) + h * 61.0);
    let size = mix(0.035, 0.09, (h - 0.90) * 10.0);
    let star = smoothstep(size, 0.0, sd) * tw * smoothstep(moon_r * 1.25, moon_r * 2.4, d);
    col = col + vec3<f32>(0.86, 0.88, 1.0) * star * 0.95;
  }

  // Moonlight halo scales with illuminated fraction.
  let halo = exp(-max(d - moon_r, 0.0) * 6.5) * (0.05 + 0.22 * illum);
  col = col + vec3<f32>(0.95, 0.86, 0.66) * halo;

  // Soft vignette toward the text column keeps type contrast high.
  col = col * (1.0 - 0.18 * smoothstep(0.45, 1.0, uv.x));
  return vec4<f32>(col, 0.97);
}
`;

// Darker basalt plains, as directions on the visible hemisphere [x, y, z, sphere radius].
const MARIA = [
  [-0.3, 0.38, 0.88, 0.7],
  [-0.08, 0.5, 0.86, 0.6],
  [0.2, 0.36, 0.91, 0.66],
  [0.42, 0.1, 0.9, 0.58],
  [-0.5, -0.04, 0.86, 0.64],
  [-0.3, -0.2, 0.93, 0.56],
  [0.02, -0.46, 0.89, 0.52],
  [0.44, -0.4, 0.8, 0.46],
];

function phaseName(f) {
  if (f < 0.0339 || f >= 0.9661) return "New Moon";
  if (f < 0.216) return "Waxing Crescent";
  if (f < 0.284) return "First Quarter";
  if (f < 0.466) return "Waxing Gibbous";
  if (f < 0.534) return "Full Moon";
  if (f < 0.716) return "Waning Gibbous";
  if (f < 0.784) return "Last Quarter";
  return "Waning Crescent";
}

function fmtSpan(days) {
  const d = Math.floor(days);
  const h = Math.floor((days - d) * 24);
  return d > 0 ? `${d}d ${h}h` : `${h}h`;
}

function Stat({ label, value }) {
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
      <span style={{ fontSize: 9, fontWeight: "semibold", letterSpacing: 1.4, color: "rgba(236,230,214,0.46)" }}>
        {label}
      </span>
      <span style={{ fontSize: 13, fontWeight: "semibold", color: "#ece6d6", fontVariant: "tabular-nums" }}>
        {value}
      </span>
    </div>
  );
}

export default function LunarObservatory() {
  const time = useSource("system.time") || {};
  const [hemi, setHemi] = usePersistedState("hemisphere", "N");

  const now = Number(time.unixMs || Date.now());
  const age = ((((now - REF_NEW_MOON_MS) / DAY_MS) % SYNODIC_DAYS) + SYNODIC_DAYS) % SYNODIC_DAYS;
  const frac = age / SYNODIC_DAYS;
  const theta = frac * Math.PI * 2;
  const illum = (1 - Math.cos(theta)) / 2;
  const toFull = (frac < 0.5 ? 0.5 - frac : 1.5 - frac) * SYNODIC_DAYS;
  const toNew = (1 - frac) * SYNODIC_DAYS;
  const mirror = hemi === "S" ? -1 : 1; // southern skies see the lit limb flipped
  const sec = Number(time.second || 0);

  const gold = "#e8c483";
  const bone = "#ece6d6";
  const trackW = 216;
  const trackLabel = { fontSize: 8, fontWeight: "semibold", letterSpacing: 1.2, color: "rgba(236,230,214,0.38)" };

  return (
    <div
      key="lunar-root"
      style={{
        width: W,
        height: H,
        position: "relative",
        borderRadius: 20,
        overflow: "hidden",
        borderWidth: 1,
        borderColor: "rgba(232,196,131,0.18)",
        boxShadow: "0 18px 48px rgba(0,0,0,0.45)",
      }}
    >
      <canvas3d
        key="lunar-stage"
        width={W - 2}
        height={H - 2}
        style={{ position: "absolute", top: 0, left: 0, borderRadius: 19 }}
        draw={(ctx) => {
          ctx.shader(SKY_WGSL, {
            time: sec + age,
            uniforms: [MOON_PX_X / W, 0.5, illum, MOON_R_UV],
          });
          ctx.camera([0, 0, 6], [0, 0, 0], { fovDeg: 30 });
          ctx.ambient("#4a5a86", 0.1);
          ctx.light([Math.sin(theta) * mirror * 4, 0.35, -Math.cos(theta) * 4], {
            color: "#fff1dc",
            intensity: 1.3,
            kind: "directional",
          });
          // Mirrored z flips triangle winding so back-face culling keeps the outer shell.
          ctx.sphere({
            position: [MOON_X, 0, 0],
            scale: [1, 1, -1],
            color: "#ddd6c6",
            metallic: 0.0,
            roughness: 1.0,
            segments: 64,
          });
          for (const [x, y, z, s] of MARIA) {
            // Near-unit sphere sunk to the core: a broad, almost flat cap breaks the surface.
            const len = Math.hypot(x, y, z);
            const depth = 1.012 - s; // clears 64-seg facet error, keeps the relief shallow
            ctx.sphere({
              position: [MOON_X + (x / len) * mirror * depth, (y / len) * depth, (z / len) * depth],
              scale: [s, s, -s],
              color: "#b2ab9d",
              metallic: 0.0,
              roughness: 1.0,
              segments: 64,
            });
          }
        }}
      />

      <div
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
        <div style={{ width: 204, flexShrink: 0 }} />

        <div style={{ display: "flex", flexDirection: "column", justifyContent: "space-between", flexGrow: 1 }}>
          <div style={{ display: "flex", flexDirection: "row", justifyContent: "space-between", alignItems: "center" }}>
            <span style={{ fontSize: 10, fontWeight: "bold", letterSpacing: 2.2, color: gold }}>
              LUNAR OBSERVATORY
            </span>
            <div
              key="hemi-toggle"
              onClick={() => setHemi(hemi === "S" ? "N" : "S")}
              style={{
                display: "flex",
                alignItems: "center",
                padding: [2, 8],
                borderRadius: 9,
                borderWidth: 1,
                borderColor: "rgba(232,196,131,0.32)",
                background: "rgba(232,196,131,0.08)",
                _hover: { background: "rgba(232,196,131,0.2)", borderColor: "rgba(232,196,131,0.6)" },
                _active: { opacity: 0.7 },
              }}
            >
              <span style={{ fontSize: 9, fontWeight: "semibold", letterSpacing: 1.2, color: bone }}>
                {hemi === "S" ? "S · HEMI" : "N · HEMI"}
              </span>
            </div>
          </div>

          <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>
            <span style={{ fontFamily: "Segoe UI Variable Display", fontSize: 25, fontWeight: "semibold", color: bone }}>
              {phaseName(frac)}
            </span>
            <div style={{ display: "flex", flexDirection: "row", alignItems: "flex-end", gap: 8 }}>
              <span
                style={{
                  fontFamily: "Segoe UI Variable Display",
                  fontSize: 40,
                  fontWeight: "light",
                  color: bone,
                  fontVariant: "tabular-nums",
                  lineHeight: 1.05,
                }}
              >
                {`${Math.round(illum * 100)}%`}
              </span>
              <span style={{ fontSize: 11, color: "rgba(236,230,214,0.58)", paddingBottom: 8 }}>illuminated</span>
            </div>
          </div>

          <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
            <div style={{ display: "flex", flexDirection: "row", justifyContent: "space-between" }}>
              <Stat label="AGE" value={`${age.toFixed(1)} d`} />
              <Stat label="FULL IN" value={fmtSpan(toFull)} />
              <Stat label="NEW IN" value={fmtSpan(toNew)} />
            </div>
            <canvas
              key="lunation-track"
              width={trackW}
              height={12}
              draw={(ctx) => {
                const y = 6;
                ctx.roundRect(0, y - 1.5, trackW, 3, 1.5, { fill: "rgba(236,230,214,0.12)" });
                ctx.roundRect(0, y - 1.5, Math.max(3, trackW * frac), 3, 1.5, { fill: "rgba(232,196,131,0.55)" });
                ctx.circle(trackW / 2, y, 2.5, { fill: "rgba(236,230,214,0.45)" });
                const mx = Math.min(trackW - 5, Math.max(5, trackW * frac));
                ctx.radialGlow(mx, y, 11, 6, { inner: "rgba(232,196,131,0.55)", outer: "rgba(232,196,131,0)" });
                ctx.circle(mx, y, 4, { fill: gold, stroke: "#0b0f1a", strokeWidth: 1.5 });
              }}
            />
            <div style={{ display: "flex", flexDirection: "row", justifyContent: "space-between", marginTop: -6 }}>
              <span style={trackLabel}>NEW</span>
              <span style={trackLabel}>FULL</span>
              <span style={trackLabel}>NEW</span>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
