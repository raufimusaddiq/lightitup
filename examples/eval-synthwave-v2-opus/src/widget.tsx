// Neon Apollo - a marble Greek head, split by glowing neon fissures and wearing a wraparound
// visor, floating in front of a slit synthwave sun over a scrolling grid.

const W = 360;
const H = 540;
const CANVAS_H = 440;

const g = (x: number) => Math.exp(-x * x);
const clamp01 = (v: number) => Math.max(0, Math.min(1, v));

// Catmull-Rom through [y, v] knots (non-uniform y, interpolated per segment).
function curve(tab: number[][], y: number) {
  const n = tab.length;
  if (y <= tab[0][0]) return tab[0][1];
  if (y >= tab[n - 1][0]) return tab[n - 1][1];
  let i = 0;
  while (y > tab[i + 1][0]) i++;
  const p0 = tab[Math.max(0, i - 1)][1], p1 = tab[i][1], p2 = tab[i + 1][1], p3 = tab[Math.min(n - 1, i + 2)][1];
  const t = (y - tab[i][0]) / (tab[i + 1][0] - tab[i][0]);
  const t2 = t * t, t3 = t2 * t;
  return 0.5 * (2 * p1 + (-p0 + p2) * t + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t2 + (-p0 + 3 * p1 - 3 * p2 + p3) * t3);
}

// Head profile (local units, face looks toward +Z, y = chin..crown).
const RX = [[-1.0, 0.2], [-0.88, 0.44], [-0.65, 0.58], [-0.4, 0.64], [-0.15, 0.68], [0.1, 0.7], [0.35, 0.72], [0.6, 0.69], [0.8, 0.6], [0.95, 0.44], [1.06, 0.14]];
const ZF = [[-1.0, 0.36], [-0.88, 0.6], [-0.65, 0.66], [-0.4, 0.74], [-0.15, 0.72], [0.1, 0.66], [0.3, 0.74], [0.55, 0.72], [0.8, 0.6], [0.95, 0.42], [1.06, 0.14]];
const ZB = [[-1.0, 0.1], [-0.88, 0.24], [-0.65, 0.44], [-0.4, 0.64], [-0.15, 0.82], [0.1, 0.92], [0.35, 0.96], [0.6, 0.92], [0.8, 0.76], [0.95, 0.5], [1.06, 0.14]];
const ZC = [[-1.0, 0.16], [-0.7, 0.06], [-0.3, -0.04], [0.3, -0.08], [1.06, -0.1]];

function nose(y: number) {
  if (y > 0.24 || y < -0.3) return 0;
  if (y > -0.17) return Math.pow((0.24 - y) / 0.41, 1.2);
  return clamp01(1 - Math.pow((-0.17 - y) / 0.12, 2));
}

// Radial offset of facial features at angle th (0 = front) and height y.
function features(th: number, y: number) {
  const a = Math.abs(th);
  const nk = nose(y);
  let d = 0.2 * nk * g(th / (0.06 + 0.06 * nk));
  d -= 0.11 * g((a - 0.36) / 0.17) * g((y - 0.06) / 0.1); // eye sockets
  d += 0.06 * g((y - 0.25) / 0.06) * g(th / 0.65); // brow ridge
  d -= 0.03 * g((y - 0.2) / 0.04) * g(th / 0.08); // glabella dip
  d += 0.06 * g((y + 0.42) / 0.045) * g(th / 0.22); // upper lip
  d += 0.055 * g((y + 0.54) / 0.04) * g(th / 0.18); // lower lip
  d -= 0.04 * g((y + 0.64) / 0.04) * g(th / 0.25); // chin crease
  d += 0.07 * g((y + 0.8) / 0.07) * g(th / 0.32); // chin
  d += 0.035 * g((a - 0.75) / 0.25) * g((y + 0.05) / 0.12); // cheekbones
  d += 0.1 * g((a - 1.62) / 0.12) * g((y - 0.02) / 0.15); // ears
  return d;
}

type Level = { y: number; rx: number; zf: number; zb: number; zc: number };
const level = (y: number): Level => ({ y, rx: curve(RX, y), zf: curve(ZF, y), zb: curve(ZB, y), zc: curve(ZC, y) });

function pointAt(L: Level, th: number, extra: number): [number, number, number] {
  const c = Math.cos(th);
  const x = L.rx * Math.sin(th);
  const z = (L.zb + (L.zf - L.zb) * (c * 0.5 + 0.5)) * c;
  const len = Math.hypot(x, z) || 1;
  const d = features(th, L.y) + extra;
  return [x + (x / len) * d, L.y, z + (z / len) * d + L.zc];
}
const headPoint = (th: number, y: number, extra: number) => pointAt(level(y), th, extra);

function buildHead() {
  const rings: [number, number, number][][] = [];
  const LEVELS = 52, SEG = 52;
  for (let j = 0; j <= LEVELS; j++) {
    const L = level(-1.0 + (2.06 * j) / LEVELS);
    const ring: [number, number, number][] = [];
    for (let i = 0; i < SEG; i++) ring.push(pointAt(L, (i / SEG) * Math.PI * 2, 0));
    rings.push(ring);
  }
  return rings;
}

// Statue curls: a cap of small spheres on the cranium above a hairline.
function buildCurls() {
  const out: { position: [number, number, number]; scale: number }[] = [];
  let k = 0;
  let row = 0;
  for (let y = 0.42; y < 1.02; y += 0.09, row++) {
    const rx = curve(RX, y);
    const count = Math.max(6, Math.round(rx * 26));
    for (let i = 0; i < count; i++) {
      k++;
      const th = ((i + 0.5 * (row % 2) + Math.sin(k * 12.9898) * 0.15) / count) * Math.PI * 2;
      const a = Math.abs(Math.atan2(Math.sin(th), Math.cos(th)));
      const hairline = 0.5 - 0.55 * clamp01((a - 0.9) / 1.2); // high on the forehead, low at the back
      if (y < hairline) continue;
      const s = 0.14 + 0.04 * (Math.sin(k * 78.233) * 0.5 + 0.5);
      out.push({ position: headPoint(th, y, -0.02), scale: s * (y > 0.95 ? 0.8 : 1) });
    }
  }
  for (let y = -0.12; y < 0.42; y += 0.1, row++) {
    for (let i = 0; i < 12; i++) {
      k++;
      const th = Math.PI + ((i - 5.5 + 0.5 * (row % 2)) / 12) * 2.5;
      out.push({ position: headPoint(th, y, 0.0), scale: 0.12 + 0.03 * (Math.sin(k * 45.1) * 0.5 + 0.5) });
    }
  }
  return out;
}

const HEAD_RINGS = buildHead();
const CURLS = buildCurls();

const MARBLE_WGSL = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let yaw = s.params[0].x;
  let rel = s.world_pos - s.params[0].yzw;
  let c = cos(yaw); let sn = sin(yaw);
  let po = vec3f(c * rel.x - sn * rel.z, rel.y, sn * rel.x + c * rel.z);
  let q = po * 1.3;
  let v = fbm3(q + vec3f(fbm3(q * 0.5, 3) * 1.2), 3);
  let vein = 1.0 - smoothstep(0.0, 0.035, abs(v));
  let base = srgb_to_linear(vec3f(0.94, 0.92, 0.93));
  let veinc = srgb_to_linear(vec3f(0.55, 0.52, 0.62));
  o.albedo = mix(base, veinc, vein * 0.4);
  o.roughness = 0.42 - vein * 0.1;
  // Neon fissures: a few voronoi seams, only across a band down the statue's left cheek.
  let cell = voronoi3(po * 1.9 + vec3f(1.7, 0.3, 2.1));
  let e = cell.y - cell.x;
  let core = 1.0 - smoothstep(0.0, 0.04, e);
  let halo = 1.0 - smoothstep(0.0, 0.16, e);
  let n = fbm3(po * 1.1 + vec3f(4.0, 1.0, 0.0), 3) * 0.5 + 0.5;
  let region = smoothstep(0.55, 0.75, n + 0.45 - abs(po.x + 0.22) * 1.3) * step(-1.1, po.y);
  let pulse = 0.8 + 0.2 * sin(s.params[1].x * 2.2 + po.y * 4.0);
  let neon = srgb_to_linear(vec3f(1.0, 0.1, 0.65));
  o.albedo = mix(o.albedo, mix(o.albedo, neon, 0.6), halo * region);
  o.roughness = mix(o.roughness, 0.9, core * region);
  o.emissive = o.emissive + neon * region * pulse * (core * 9.0 + halo * halo * 0.8);
  return o;
}`;

const VISOR_WGSL = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let t = smoothstep(-0.7, 0.7, s.world_pos.x - s.params[0].y);
  let dy = (s.world_pos.y - s.params[0].z - 0.08) / 0.1;
  let edge = smoothstep(0.55, 0.95, abs(dy));
  let col = mix(srgb_to_linear(vec3f(1.0, 0.15, 0.7)), srgb_to_linear(vec3f(0.1, 0.9, 1.0)), t);
  o.albedo = vec3f(0.02, 0.0, 0.04);
  o.metalness = 1.0;
  o.roughness = 0.08;
  o.emissive = col * (0.35 + 3.5 * edge);
  return o;
}`;

const SUN_WGSL = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let p = s.uv * 2.0 - vec2f(1.0);
  let r = length(p);
  let up = -p.y; // uv origin is top-left
  let top = srgb_to_linear(vec3f(1.0, 0.85, 0.2));
  let bot = srgb_to_linear(vec3f(1.0, 0.08, 0.5));
  let col = mix(bot, top, smoothstep(-0.8, 0.8, up));
  // horizontal slits that start mid-disc and widen toward the bottom, drifting down slowly
  let k = clamp((0.15 - up) / 1.15, 0.0, 1.0);
  let slit = step(1.0 - k * 0.8, fract(up * 6.0 + s.params[1].x * 0.12)) * step(up, 0.15);
  let disc = 1.0 - smoothstep(0.98, 1.0, r);
  let a = disc * (1.0 - slit);
  o.albedo = vec3f(0.0);
  o.roughness = 1.0;
  o.emissive = col * a * 1.6;
  o.alpha = a;
  return o;
}`;

const GRID_WGSL = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let p = s.world_pos.xz;
  let scroll = s.params[1].x * 0.35;
  let gx = abs(fract(p.x * 1.6) - 0.5);
  let gz = abs(fract(p.y * 1.6 + scroll) - 0.5);
  let w = fwidth(p * 1.6);
  let line = max(1.0 - smoothstep(0.0, w.x * 1.5, gx), 1.0 - smoothstep(0.0, w.y * 1.5, gz));
  let fade = 1.0 - smoothstep(1.0, 4.0, length(p - vec2f(0.0, -0.4)));
  o.albedo = vec3f(0.0);
  o.roughness = 1.0;
  o.emissive = srgb_to_linear(vec3f(0.8, 0.2, 1.0)) * line * fade * 2.0;
  o.alpha = clamp(line * fade + 0.35 * fade, 0.0, 1.0);
  return o;
}`;

const SKY_WGSL = `
fn sky(dir: vec3f) -> vec3f {
  let h = dir.y;
  let zen = srgb_to_linear(vec3f(0.16, 0.08, 0.3));
  let hor = srgb_to_linear(vec3f(0.9, 0.4, 0.65));
  let gnd = srgb_to_linear(vec3f(0.05, 0.02, 0.12));
  let up = mix(hor, zen, smoothstep(0.0, 0.6, h));
  let side = mix(srgb_to_linear(vec3f(0.2, 0.75, 1.0)), up, smoothstep(-0.3, 0.6, dir.x));
  return select(mix(hor * 0.5, gnd, smoothstep(0.0, -0.4, h)), side, h > 0.0);
}`;

// One folded laurel leaf (raised midrib along +X, faces +Z), instanced around the head.
function leafGeometry(len: number, wid: number) {
  const positions: number[] = [];
  const indices: number[] = [];
  const N = 10;
  for (let i = 0; i <= N; i++) {
    const u = i / N, x = u * len, w = wid * Math.pow(Math.sin(Math.PI * u), 0.7), rib = 0.014 * Math.sin(Math.PI * u);
    positions.push(x, w, 0, x, 0, rib, x, -w, 0);
    if (i < N) {
      const a = i * 3, b = a + 3;
      indices.push(a, a + 1, b, b, a + 1, b + 1, a + 1, a + 2, b + 1, b + 1, a + 2, b + 2);
    }
  }
  return { positions, indices };
}
const LEAF = leafGeometry(0.24, 0.05);

function buildWreath() {
  const out: { position: [number, number, number]; rotation: [number, number, number] }[] = [];
  for (let side = -1; side <= 1; side += 2) {
    for (let i = 0; i < 12; i++) {
      const th = side * (0.28 + i * 0.2);
      for (let r = -1; r <= 1; r += 2) {
        out.push({ position: headPoint(th + side * r * 0.05, 0.5 - i * 0.025 + r * 0.04, 0.05), rotation: [0, th, (side > 0 ? Math.PI : 0) + side * r * 0.5] });
      }
    }
  }
  return out;
}
const WREATH = buildWreath();

export default function NeonApollo() {
  const time = useSource("system.time");
  const media = useSource("media.now_playing");
  const playPause = useAction("play_pause");
  const now = Number((time && time.unixMs) || Date.now());
  const t = (now % 3600000) / 1000;
  const yaw = Math.sin(t * 0.25) * 0.32;
  const HEAD_POS: [number, number, number] = [0, 0.2, 0];

  const draw = (ctx: CanvasContext3D) => {
    ctx.clear(null);
    ctx.camera([0, 0.9, 8.4], [0, -0.45, 0], { fov: 30 });
    ctx.toneMapping("neutral");
    ctx.exposure(1.0);
    ctx.bloom({ threshold: 1.0, strength: 0.55, radius: 0.5 });
    ctx.environment({ wgsl: SKY_WGSL, intensity: 0.55 });
    ctx.ambient("#3a2a5a", 0.2);
    ctx.light("directional", { position: [4.5, 3.5, 4], color: "#fff4fa", intensity: 2.4, castShadow: true });
    ctx.light("directional", { position: [-5, 2, -3], color: "#ff2fb4", intensity: 4 });
    ctx.light("directional", { position: [5, 1, -3], color: "#20e4ff", intensity: 4.5 });
    ctx.light("point", { position: [0, -2.0, 1.6], color: "#ff3cc8", intensity: 3, distance: 5 });

    const params = [yaw, HEAD_POS[0], HEAD_POS[1], HEAD_POS[2], t, 0, 0, 0];

    // Sun + grid backdrop
    ctx.plane({ key: "sun", position: [0, 0.3, -3.4], width: 3.7, height: 3.7, opacity: 0.999, wgsl: SUN_WGSL, uniforms: params });
    ctx.plane({ key: "grid", position: [0, -2.35, -0.6], rotation: [-Math.PI / 2, 0, 0], width: 9, height: 7, opacity: 0.999, side: "double", wgsl: GRID_WGSL, uniforms: params });

    // Pedestal: dark chrome plinth with neon trim
    ctx.lathe([[0, -2.35], [0.95, -2.35], [0.95, -2.2], [0.82, -2.15], [0.78, -1.95], [0.86, -1.9], [0.86, -1.82], [0.0, -1.82]], {
      key: "pedestal", segments: 64, color: "#2a1840", metalness: 1, roughness: 0.22, castShadow: true, receiveShadow: true,
    });
    ctx.torus({ position: [0, -2.18, 0], rotation: [Math.PI / 2, 0, 0], radius: 0.93, tube: 0.018, segments: 96, color: "#000000", emissive: "#2df0ff", emissiveIntensity: 4 });
    ctx.torus({ position: [0, -1.86, 0], rotation: [Math.PI / 2, 0, 0], radius: 0.87, tube: 0.014, segments: 96, color: "#000000", emissive: "#ff3cc8", emissiveIntensity: 4 });

    ctx.group({ position: HEAD_POS, rotation: [0, yaw, 0] }, () => {
      // Bust: rounded shoulders + chest, and neck, same marble
      const chest: [number, number, number][][] = [];
      for (const [y, rx, rz] of [[-2.02, 0.92, 0.44], [-1.9, 1.04, 0.5], [-1.7, 1.04, 0.52], [-1.52, 0.9, 0.48], [-1.4, 0.62, 0.42], [-1.3, 0.4, 0.36], [-1.22, 0.34, 0.33]] as number[][]) {
        const ring: [number, number, number][] = [];
        for (let i = 0; i < 48; i++) { const a = (i / 48) * Math.PI * 2; ring.push([rx * Math.sin(a), y, rz * Math.cos(a) - 0.06]); }
        chest.push(ring);
      }
      ctx.loft(chest, { key: "bust", capBottom: true, color: "#ffffff", roughness: 0.4, castShadow: true, receiveShadow: true, wgsl: MARBLE_WGSL, uniforms: params });
      ctx.lathe([[0.36, -1.3], [0.34, -1.1], [0.33, -0.85], [0.32, -0.6], [0.3, -0.35]], {
        key: "neck", position: [0, 0, -0.1], segments: 48, color: "#ffffff", roughness: 0.4, castShadow: true, receiveShadow: true, wgsl: MARBLE_WGSL, uniforms: params,
      });
      ctx.loft(HEAD_RINGS, { key: "head", capBottom: true, capTop: true, color: "#ffffff", roughness: 0.4, castShadow: true, receiveShadow: true, wgsl: MARBLE_WGSL, uniforms: params });
      ctx.instances("icosphere", CURLS, { segments: 2, color: "#ffffff", roughness: 0.75, castShadow: true, wgsl: MARBLE_WGSL, uniforms: params });

      // Wraparound neon visor across the eyes
      const visorPath: [number, number, number][] = [];
      // follow the brow-ridge contour (not the nose) so the band reads as one continuous lens
      const brow = level(0.24);
      for (let i = 0; i <= 40; i++) { const th = -1.5 + (3.0 * i) / 40; const p = pointAt(brow, th, 0.04 + 0.07 * g(th / 0.3)); visorPath.push([p[0], 0.1, p[2]]); }
      ctx.tube(visorPath, 0.025, { key: "visor", radiusY: 0.1, radialSegments: 16, caps: true, color: "#05000a", wgsl: VISOR_WGSL, uniforms: params });

      // Chrome-gold laurel wreath: two staggered rows of leaves sweeping toward the brow
      ctx.instances(LEAF, WREATH, { side: "double", color: "#ffd36e", metalness: 0.7, roughness: 0.3, emissive: "#ff8a1e", emissiveIntensity: 0.35, castShadow: true });
    });
  };

  const playing = media && media.active && media.title;
  return (
    <div style={{ width: W, height: H, display: "flex", flexDirection: "column", position: "relative" }}>
      <canvas3d width={W} height={CANVAS_H} draw={draw} />
      <div style={{ position: "absolute", left: 0, top: CANVAS_H - 34, width: W, height: H - CANVAS_H + 34, display: "flex", flexDirection: "column", alignItems: "center", gap: 2 }}>
        <span style={{ fontFamily: "Bahnschrift", fontSize: 66, fontWeight: "bold", letterSpacing: 4, color: "#fff2fb", textShadow: "0 0 10px rgba(255,40,170,0.95)" }}>
          {(time && time.timeHm) || "--:--"}
        </span>
        <span style={{ fontFamily: "Bahnschrift", fontSize: 14, letterSpacing: 6, color: "#7cf3ff", textShadow: "0 1px 4px rgba(20,0,40,0.9)" }}>
          {String((time && time.dateDisplay) || "").toUpperCase()}
        </span>
        {playing ? (
          <span onClick={() => playPause({})} style={{ fontFamily: "Bahnschrift", fontSize: 12, letterSpacing: 1, color: "#ffb8e6", maxLines: 1, maxWidth: W - 40, textShadow: "0 1px 3px rgba(0,0,0,0.85)" }}>
            {(media.status === "playing" ? "▶ " : "❚❚ ") + media.title + (media.artist ? " — " + media.artist : "")}
          </span>
        ) : null}
      </div>
    </div>
  );
}
