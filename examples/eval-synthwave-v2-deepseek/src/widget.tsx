// Archaios // Synthwave — a marble Greek head spliced with neon.
// Cardless, floating bust on the desktop wallpaper.

const RING_N = 64;
const MON = ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"];

// [y, halfWidth, halfDepth, centerZ] chin -> crown, front is +Z
const HEAD = [
  [-0.355, 0.030, 0.056, 0.118],
  [-0.320, 0.076, 0.098, 0.128],
  [-0.282, 0.148, 0.152, 0.114],
  [-0.242, 0.192, 0.188, 0.094],
  [-0.198, 0.208, 0.218, 0.068],
  [-0.148, 0.230, 0.246, 0.037],
  [-0.096, 0.238, 0.272, 0.022],
  [-0.046, 0.254, 0.290, 0.012],
  [0.004, 0.267, 0.300, 0.006],
  [0.054, 0.274, 0.305, 0.003],
  [0.104, 0.270, 0.305, 0.000],
  [0.164, 0.262, 0.301, 0.000],
  [0.234, 0.252, 0.292, 0.002],
  [0.299, 0.244, 0.271, 0.006],
  [0.359, 0.207, 0.237, 0.012],
  [0.414, 0.163, 0.190, 0.030],
  [0.446, 0.115, 0.135, 0.050],
  [0.466, 0.055, 0.070, 0.063],
];

const HEAD_COLOR = "#e6dccb";
const HAIR_COLOR = "#4a3a30";

const DARK_WGSL = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let p = s.world_pos;
  let n = normalize(s.normal);
  let mot = 0.5 + 0.5 * fbm3(p * 3.4, 3);
  o.albedo = srgb_to_linear(vec3f(0.245, 0.170, 0.130)) * (0.62 + 0.70 * mot);
  o.roughness = 0.40 + 0.18 * mot;
  let v = normalize(s.view_dir);
  let fres = pow(1.0 - clamp(abs(dot(n, v)), 0.0, 1.0), 2.0);
  let tint = mix(srgb_to_linear(vec3f(0.22, 0.72, 1.00)), srgb_to_linear(vec3f(1.00, 0.20, 0.60)), smoothstep(-0.6, 0.6, n.x));
  o.emissive = tint * fres * (0.42 + 0.40 * s.params[0].x);
  return o;
}
`;

const MARBLE_WGSL = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let p = s.world_pos;
  let n = normalize(s.normal);
  let mot = 0.5 + 0.5 * fbm3(p * 2.4, 3);
  let base = srgb_to_linear(vec3f(0.880, 0.845, 0.790));
  var alb = base * (0.92 + 0.10 * mot);
  alb = mix(alb, srgb_to_linear(vec3f(0.63, 0.57, 0.54)), 0.08 * mot);
  let warp = fbm3(p * 2.0, 3);
  let cr = abs(fbm3(p * 1.55 + warp * 0.50, 3));
  let seam = 1.0 - smoothstep(0.0, 0.016, cr);
  let mask = smoothstep(0.30, 0.72, 0.5 + 0.5 * fbm3(p * 0.85, 2));
  let hot = seam * mask;
  o.albedo = mix(alb, srgb_to_linear(vec3f(0.09, 0.02, 0.06)), hot * 0.75);
  o.roughness = 0.33 + 0.09 * mot;
  let v = normalize(s.view_dir);
  let fres = pow(1.0 - clamp(abs(dot(n, v)), 0.0, 1.0), 2.4);
  let side = smoothstep(-0.8, 0.8, n.x);
  let tint = mix(srgb_to_linear(vec3f(0.18, 0.80, 1.00)), srgb_to_linear(vec3f(1.00, 0.16, 0.62)), side);
  var em = tint * fres * (0.34 + 0.42 * s.params[0].x);
  em += srgb_to_linear(vec3f(1.00, 0.22, 0.68)) * hot * 1.9;
  o.emissive = em;
  return o;
}
`;

const SKY_WGSL = `
fn sky(dir: vec3f) -> vec3f {
  let d = normalize(dir);
  let up = clamp(d.y * 0.5 + 0.5, 0.0, 1.0);
  var c = mix(vec3f(0.020, 0.008, 0.036), vec3f(0.14, 0.035, 0.24), up);
  let band = exp(-pow(d.y * 5.0, 2.0));
  c += vec3f(0.95, 0.13, 0.46) * band * 0.40;
  let key = pow(max(dot(d, normalize(vec3f(-0.55, 0.35, 0.75))), 0.0), 10.0);
  c += vec3f(1.00, 0.52, 0.82) * key * 1.10;
  let fill = pow(max(dot(d, normalize(vec3f(0.85, 0.25, 0.35))), 0.0), 12.0);
  c += vec3f(0.24, 0.80, 1.00) * fill * 0.80;
  return c;
}
`;

function lerp(a, b, t) {
  return a + (b - a) * t;
}

function ss(a, b, x) {
  const t = Math.max(0, Math.min(1, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
}

function gs(x, mu, sig) {
  const t = (x - mu) / sig;
  return Math.exp(-t * t);
}

function headAt(y) {
  const k = 0.96;
  if (y <= HEAD[0][0]) return [HEAD[0][1] * k, HEAD[0][2] * k, HEAD[0][3]];
  for (let i = 1; i < HEAD.length; i++) {
    if (y <= HEAD[i][0]) {
      const a = HEAD[i - 1];
      const b = HEAD[i];
      const t = (y - a[0]) / (b[0] - a[0]);
      return [lerp(a[1], b[1], t) * k, lerp(a[2], b[2], t) * k, lerp(a[3], b[3], t)];
    }
  }
  const l = HEAD[HEAD.length - 1];
  return [l[1] * k, l[2] * k, l[3]];
}

function headFront(y) {
  const r = headAt(y);
  return r[2] + r[1];
}

function headShape(c) {
  return c > 0 ? Math.pow(c, 0.68) : c;
}

function faceZ(x, y) {
  const r = headAt(y);
  const s = Math.min(0.985, Math.abs(x) / r[0]);
  const c = Math.sqrt(1 - s * s);
  return r[2] + r[1] * headShape(c);
}

function headRing(ring) {
  const y = ring[0];
  const w = ring[1] * 0.96;
  const d = ring[2] * 0.96;
  const cz = ring[3];
  const pts = [];
  for (let i = 0; i < RING_N; i++) {
    const th = (i / RING_N) * Math.PI * 2;
    const s = Math.sin(th);
    const c = Math.cos(th);
    let x = w * s;
    let z = cz + d * headShape(c);
    const f = ss(0.10, 0.62, c);
    if (f > 0.001) {
      let dz = 0;
      dz += 0.024 * gs(y, 0.092, 0.026) * gs(x, 0, 0.20);
      dz -= 0.023 * gs(y, 0.045, 0.028) * (gs(x, 0.107, 0.052) + gs(x, -0.107, 0.052));
      dz += 0.010 * gs(y, -0.062, 0.048) * (gs(x, 0.158, 0.062) + gs(x, -0.158, 0.062));
      dz += 0.013 * gs(y, -0.202, 0.014) * gs(x, 0, 0.078);
      dz -= 0.009 * gs(y, -0.223, 0.009) * gs(x, 0, 0.095);
      dz += 0.016 * gs(y, -0.243, 0.015) * gs(x, 0, 0.072);
      dz -= 0.005 * gs(y, -0.178, 0.020) * gs(x, 0, 0.013);
      dz += 0.011 * gs(y, -0.298, 0.026) * gs(x, 0, 0.090);
      dz -= 0.006 * gs(y, -0.330, 0.012) * gs(x, 0, 0.085);
      z += dz * f;
    }
    pts.push([x, y, z]);
  }
  return pts;
}

function noseRings() {
  const prof = [
    [0.078, 0.024, 0.024, -0.010],
    [0.030, 0.027, 0.036, -0.014],
    [-0.018, 0.034, 0.050, -0.019],
    [-0.066, 0.046, 0.058, -0.022],
    [-0.100, 0.060, 0.060, -0.020],
    [-0.126, 0.058, 0.042, -0.034],
    [-0.146, 0.042, 0.018, -0.050],
  ];
  const rings = [];
  for (let k = 0; k < prof.length; k++) {
    const p = prof[k];
    const cz = headFront(p[0]) + p[3];
    const ring = [];
    for (let i = 0; i < 20; i++) {
      const th = (i / 20) * Math.PI * 2;
      ring.push([p[1] * Math.sin(th), p[0], cz + p[2] * Math.cos(th)]);
    }
    rings.push(ring);
  }
  return rings;
}

function arcPath(y, x0, x1, lift, sign) {
  const pts = [];
  const n = 11;
  for (let i = 0; i <= n; i++) {
    const u = i / n;
    const x = lerp(x0, x1, u);
    const arc = Math.sin(u * Math.PI) * lift * sign;
    const yy = y + arc;
    pts.push([x, yy, faceZ(x, yy) + 0.004]);
  }
  return pts;
}

function hairPoint(theta, t) {
  const back = (1 - Math.cos(theta)) * 0.5;
  const y0 = 0.215 - 0.42 * Math.pow(back, 1.4) - 0.018 * gs(theta, 0, 0.45);
  const y = y0 + (0.462 - y0) * t;
  const hr = headAt(y);
  const s = Math.sin(theta);
  const c = Math.cos(theta);
  let b = 0.078 * ss(0.03, 0.40, t) * (0.62 + 0.88 * back);
  b += 0.085 * back * ss(0.05, 0.45, t);
  b += 0.032 * Math.sin(theta * 5.0 + t * 2.0 + 1.7) * ss(0.08, 0.42, t) * (0.45 + 0.55 * back);
  b += 0.018 * Math.sin(theta * 9.0 - t * 3.4 - 0.6) * ss(0.18, 0.62, t);
  b += 0.008 * Math.sin(theta * 17.0 + t * 6.0) * ss(0.35, 0.80, t);
  return [hr[0] * s * (1 + b), y, hr[2] + hr[1] * headShape(c) * (1 + b)];
}

function leafPolygon(sweep) {
  const pts = [
    [0, 0.052], [0.020, 0.030], [0.024, 0.0], [0.015, -0.028],
    [0, -0.046], [-0.015, -0.028], [-0.024, 0.0], [-0.020, 0.030],
  ];
  const cs = Math.cos(sweep);
  const sn = Math.sin(sweep);
  return pts.map(function (p) {
    return [p[0] * cs - p[1] * sn, p[0] * sn + p[1] * cs];
  });
}

let CACHE = null;

function build() {
  if (CACHE) return CACHE;
  const headRings = HEAD.map(headRing);
  const hairRings = [];
  for (let k = 0; k <= 13; k++) {
    const t = k / 13;
    const ring = [];
    for (let i = 0; i < RING_N; i++) ring.push(hairPoint((i / RING_N) * Math.PI * 2, t));
    hairRings.push(ring);
  }
  const roll = [];
  for (let i = 0; i < RING_N; i++) {
    const th = (i / RING_N) * Math.PI * 2;
    const p = hairPoint(th, 0.0);
    const hr = headAt(p[1]);
    let ox = p[0];
    let oz = p[2] - hr[2];
    const ol = Math.hypot(ox, oz) || 1;
    roll.push([p[0] + (ox / ol) * 0.014, p[1] + 0.004, p[2] + (oz / ol) * 0.014]);
  }
  const locks = [];
  const leaves = [];
  for (let i = 0; i < 18; i++) {
    leaves.push(leafPolygon(i % 2 === 0 ? 0.62 : -0.62));
  }
  const lids = [];
  const dir = [[0.048, 0.170], [-0.048, -0.170]];
  for (let e = 0; e < 2; e++) {
    lids.push(arcPath(0.066, dir[e][0], dir[e][1], 0.011, 1));
    lids.push(arcPath(0.020, dir[e][0], dir[e][1], 0.005, -1));
  }
  const creases = [];
  for (let e = 0; e < 2; e++) {
    const pts = [];
    const a0 = e === 0 ? 0.052 : -0.168;
    const a1 = e === 0 ? 0.168 : -0.052;
    for (let i = 0; i <= 10; i++) {
      const u = i / 10;
      const x = lerp(a0, a1, u);
      const yy = 0.045 + 0.004 * Math.sin(u * Math.PI);
      pts.push([x, yy, faceZ(x, yy) - 0.004]);
    }
    creases.push(pts);
  }
  CACHE = {
    headRings: headRings,
    nose: noseRings(),
    hair: hairRings,
    roll: roll,
    leaves: leaves,
    lids: lids,
    creases: creases,
  };
  return CACHE;
}

function drawStatue(ctx, pulse) {
  const G = build();
  ctx.clear(null);

  ctx.camera([0.14, 0.03, 3.25], [0, 0.02, 0], { fov: 32 });

  ctx.environment({ wgsl: SKY_WGSL, intensity: 0.36 });
  ctx.ambient("#6a3a7a", 0.07);

  ctx.light("directional", { position: [-3.0, 1.7, 1.1], color: "#ffffff", intensity: 3.4 });
  ctx.light("directional", { position: [2.8, 0.7, 1.5], color: "#5cd6ff", intensity: 0.5 });
  ctx.light("directional", { position: [1.7, 1.8, -2.8], color: "#ff2f9e", intensity: 2.8 });
  ctx.light("directional", { position: [-2.0, 0.3, -2.4], color: "#3f7cff", intensity: 0.9 });

  ctx.bloom({ threshold: 1.7, strength: 0.22, radius: 0.08 });
  ctx.toneMapping("neutral");
  ctx.exposure(0.95);

  // neon halo rings, behind everything
  ctx.torus({ position: [0, -0.20, -0.92], radius: 0.505, tube: 0.0064, color: "#2a0016", emissive: "#ff2f9e", emissiveIntensity: 2.3, roughness: 0.4 });
  ctx.torus({ position: [0, -0.20, -0.97], radius: 0.430, tube: 0.0028, color: "#00181e", emissive: "#66f0ff", emissiveIntensity: 1.5, roughness: 0.4 });

  ctx.group({ rotation: [0.02, -0.30, 0.03] }, function () {
    const marble = { color: HEAD_COLOR, roughness: 0.4, metalness: 0.0, wgsl: MARBLE_WGSL, uniforms: [pulse], receiveShadow: true };

    // neck
    ctx.lathe(
      [[0.150, -0.620], [0.158, -0.560], [0.160, -0.500], [0.156, -0.430], [0.148, -0.370], [0.130, -0.300]],
      { position: [0, 0, -0.034], scale: [1.05, 1, 0.96], color: HEAD_COLOR, roughness: 0.42, metalness: 0, wgsl: MARBLE_WGSL, uniforms: [pulse], segments: 48 }
    );
    // socle
    ctx.lathe(
      [[0.104, -0.618], [0.140, -0.640], [0.172, -0.664], [0.182, -0.692], [0.178, -0.712], [0.146, -0.734], [0.124, -0.754], [0.120, -0.800], [0.120, -0.900]],
      { position: [0, 0, -0.020], color: "#d8ccb8", roughness: 0.5, metalness: 0, wgsl: MARBLE_WGSL, uniforms: [pulse], capBottom: true, segments: 48 }
    );
    ctx.torus({ position: [0, -0.782, -0.020], rotation: [Math.PI / 2, 0, 0], radius: 0.120, tube: 0.009, color: "#ffce7d", metalness: 1, roughness: 0.3, emissive: "#6b3808", emissiveIntensity: 0.6 });

    // head
    ctx.loft(G.headRings, Object.assign({ capBottom: true, capTop: true }, marble));

    // nose
    ctx.loft(G.nose, Object.assign({ capBottom: true, capTop: true }, marble));

    // serene closed eyes: marble almond + lash crease
    for (let i = 0; i < 2; i++) {
      const sgn = i === 0 ? 1 : -1;
      const ex = 0.104 * sgn;
      const ez = faceZ(ex, 0.045) - 0.017;
      ctx.sphere({ position: [ex, 0.045, ez], scale: [1.28, 0.60, 0.58], radius: 0.030, color: HEAD_COLOR, roughness: 0.38, wgsl: MARBLE_WGSL, uniforms: [pulse] });
      ctx.tube(G.creases[i], 0.0038, { radialSegments: 5, caps: true, color: "#7d6a5e", roughness: 0.7 });
    }

    // eyelids
    for (let i = 0; i < G.lids.length; i++) {
      ctx.tube(G.lids[i], 0.0068, { radialSegments: 6, caps: true, color: HEAD_COLOR, roughness: 0.42, wgsl: MARBLE_WGSL, uniforms: [pulse] });
    }

    // ears

    // hair shell + hairline roll
    ctx.loft(G.hair, { capTop: true, color: HAIR_COLOR, roughness: 0.6, metalness: 0, wgsl: DARK_WGSL, uniforms: [pulse * 0.6] });
    ctx.tube(G.roll, 0.024, { closed: true, radialSegments: 8, caps: true, color: "#2e2733", roughness: 0.55, metalness: 0.1 });

    // laurel wreath
    const wy = 0.255;
    const wr = headAt(wy);
    ctx.torus({ position: [0, wy, wr[2]], rotation: [Math.PI / 2, 0, 0], radius: 0.274, tube: 0.0055, scale: [1, 1, 1.10], color: "#ffce7d", metalness: 1, roughness: 0.30, emissive: "#6b3808", emissiveIntensity: 0.7 });
    for (let i = 0; i < G.leaves.length; i++) {
      const a = (i / G.leaves.length) * Math.PI * 2;
      const lw = wr[0] * 1.145;
      const ld = wr[1] * 1.145;
      ctx.extrude(G.leaves[i], 0.010, {
        position: [lw * Math.sin(a), wy + (i % 2 === 0 ? 0.006 : -0.006), wr[2] + ld * Math.cos(a)],
        rotation: [0, a, 0],
        color: "#ffd08a",
        metalness: 1,
        roughness: 0.28,
        emissive: "#8a4a10",
        emissiveIntensity: 0.55,
      });
    }

    // forehead neon gem (the splice)
    ctx.octahedron({ position: [0, 0.175, headFront(0.175) + 0.014], scale: [0.62, 1.35, 0.52], radius: 0.042, color: "#3a0024", emissive: "#ff2f9e", emissiveIntensity: 4.0, roughness: 0.3 });
  });
}

function drawBackdrop(c) {
  const hz = 406;
  const cx = 190;
  for (let i = -10; i <= 10; i++) {
    c.line(cx + i * 5.5, hz, cx + i * 78, 500, { stroke: "rgba(255,70,190,0.20)", width: 1 });
  }
  for (let k = 0; k < 10; k++) {
    const t = Math.pow(k / 10, 2.3);
    const y = hz + t * 94;
    c.line(0, y, 380, y, { stroke: "rgba(255,80,195,0.15)", width: 1 });
  }
  c.line(0, hz, 380, hz, { stroke: "rgba(130,242,255,0.34)", width: 1 });
}

function drawEq(c, bands, sec) {
  const vals = [];
  for (let i = 0; i < 16; i++) {
    const live = bands.length ? (bands[i] || 0) : 0;
    const idle = 0.10 + 0.075 * (0.5 + 0.5 * Math.sin(i * 0.85 + sec * 1.7));
    vals.push(Math.max(idle, live));
  }
  c.bars(0, 0, 54, 30, vals, { fill: "#ff3ea5", gap: 1, radius: 1 });
}

export default function ArchaiosSynthwave() {
  const time = useSource("system.time");
  const fft = useSource("audio.fft");
  const play = useAction("play");
  const volume = useAction("volume");

  const bands = fft && fft.bands ? fft.bands : [];
  let pulse = 0;
  if (bands.length) {
    pulse = Math.min(1, ((bands[2] || 0) + (bands[5] || 0) + (bands[8] || 0)) / 3 * 2.4);
  }

  const unix = Number(time.unixMs || Date.now());
  const d = new Date(unix);
  const sec = Number(time.second || d.getSeconds() || 0);
  const hm = time.timeHm || (String(d.getHours()).padStart(2, "0") + ":" + String(d.getMinutes()).padStart(2, "0"));
  const parts = String(hm).split(":");
  const hh = parts[0] || "00";
  const mm = parts[1] || "00";
  const weekday = (time.weekdayShort || ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"][d.getDay()] || "").toUpperCase();
  const dateStr = weekday + " " + String(d.getDate()).padStart(2, "0") + " " + MON[d.getMonth()] + " " + d.getFullYear();

  const clockStyle = {
    fontSize: 56,
    lineHeight: 1,
    fontFamily: "Consolas",
    color: "#fff0f8",
    letterSpacing: -2,
    textShadow: "0 0 16px rgba(255,45,150,0.50), 0 2px 6px rgba(0,0,0,0.75)",
  };

  return (
    <div
      style={{ width: 380, height: 500, position: "relative", display: "flex", flexDirection: "column", overflow: "hidden" }}
      onClick={function () { play(); }}
      onWheel={function (ev) { volume({ delta: (ev.delta || 0) > 0 ? -4 : 4 }); }}
    >
      <canvas width={380} height={500} draw={drawBackdrop} style={{ position: "absolute", left: 0, top: 0, width: 380, height: 500 }} />
      <canvas3d width={380} height={500} draw={function (ctx) { drawStatue(ctx, pulse); }} style={{ position: "absolute", left: 0, top: 0, width: 380, height: 500 }} />

      <div style={{ position: "absolute", left: 22, top: 16, display: "flex", flexDirection: "column", alignItems: "flex-start" }}>
        <div style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 7 }}>
          <div style={{ width: 18, height: 2, background: "#ff3ea5" }} />
          <span style={{ fontSize: 9, fontFamily: "Bahnschrift", fontWeight: "bold", letterSpacing: 3.4, color: "#ffa8d8", textShadow: "0 1px 3px rgba(0,0,0,0.85)" }}>ΑΡΧΑΙΟΣ 1984</span>
        </div>
        <div style={{ display: "flex", flexDirection: "row", alignItems: "flex-end", marginTop: 3 }}>
          <span style={clockStyle}>{hh}</span>
          <span style={{ fontSize: 44, lineHeight: 1, fontFamily: "Consolas", color: "#ff5fb0", opacity: sec % 2 === 0 ? 1 : 0.35, textShadow: "0 2px 6px rgba(0,0,0,0.7)" }}>:</span>
          <span style={clockStyle}>{mm}</span>
        </div>
        <span style={{ marginTop: 7, fontSize: 10, fontFamily: "Bahnschrift", letterSpacing: 3, color: "#8ef2ff", textShadow: "0 1px 4px rgba(0,0,0,0.9)" }}>{dateStr}</span>
      </div>

      <div style={{ position: "absolute", right: 22, top: 22, display: "flex", flexDirection: "column", alignItems: "flex-end" }}>
        <canvas width={54} height={30} draw={function (c) { drawEq(c, bands, sec); }} />
        <span style={{ marginTop: 4, fontSize: 7, fontFamily: "Bahnschrift", letterSpacing: 2.4, color: "#7fe6ff" }}>SPECTRUM</span>
      </div>

      <div style={{ position: "absolute", left: 22, bottom: 16, display: "flex", flexDirection: "row", alignItems: "center", gap: 6 }}>
        <span style={{ fontSize: 8, fontFamily: "Bahnschrift", letterSpacing: 2.4, color: "rgba(255,190,225,0.8)", textShadow: "0 1px 3px rgba(0,0,0,0.9)" }}>CLICK PLAY · SCROLL VOL</span>
      </div>
    </div>
  );
}
