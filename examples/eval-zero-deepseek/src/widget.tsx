// Orrery — a brass armillary clock floating on the wallpaper.
// Three tilted orbits carry the hour / minute / second hands as planets
// around a warm star. Nothing is drawn behind it.

const TAU = Math.PI * 2;

const SKY = `
fn sky(dir: vec3f) -> vec3f {
  let d = normalize(dir);
  let y = clamp(d.y * 0.5 + 0.5, 0.0, 1.0);
  let ground = vec3f(0.035, 0.028, 0.022);
  let horizon = vec3f(0.260, 0.205, 0.150);
  let zenith = vec3f(0.360, 0.410, 0.540);
  var c = mix(ground, horizon, pow(y, 0.7));
  c = mix(c, zenith, pow(y, 3.0));
  let key = pow(max(dot(d, normalize(vec3f(0.55, 0.80, 0.35))), 0.0), 24.0);
  let rim = pow(max(dot(d, normalize(vec3f(-0.70, 0.15, -0.50))), 0.0), 8.0);
  c = c + vec3f(0.60, 0.54, 0.45) * key + vec3f(0.60, 0.26, 0.10) * rim;
  return c;
}`;

const RING = { metalness: 1, roughness: 0.22 };
const BRASS = { metalness: 1, roughness: 0.24 };

function orbit(ctx, cfg) {
  ctx.group({ rotationDeg: cfg.tilt }, () => {
    ctx.torus({ radius: cfg.radius, tube: cfg.tube, segments: 180, color: cfg.ring, ...RING });
    const a = cfg.angle;
    ctx.icosphere({
      radius: cfg.size,
      position: [cfg.radius * Math.cos(a), cfg.radius * Math.sin(a), 0],
      color: cfg.planet,
      emissive: cfg.glow || "#000000",
      emissiveIntensity: cfg.glow ? 0.55 : 1,
      roughness: 0.28,
      metalness: 1,
      segments: 3,
    });
  });
}

function drawScene(ctx) {
  const d = new Date(Date.now());
  const sec = d.getSeconds() + d.getMilliseconds() / 1000;
  const min = d.getMinutes() + sec / 60;
  const hr = (d.getHours() % 12) + min / 60;

  ctx.camera([0, 1.05, 3.35], [0, -0.26, 0], { fov: 42 });
  ctx.environment({ wgsl: SKY, intensity: 0.90 });
  ctx.ambient("#2b3444", 0.20);
  ctx.light("directional", {
    position: [2.6, 3.2, 2.4],
    target: [0, 0, 0],
    intensity: 4.2,
    color: "#fff1da",
  });
  ctx.light("directional", {
    position: [-2.2, 1.4, 1.8],
    target: [0, 0, 0],
    intensity: 1.1,
    color: "#9fc4ff",
  });
  ctx.light("point", {
    position: [-2.4, 0.7, -2.2],
    target: [0, 0, 0],
    intensity: 10,
    color: "#ff8a3c",
    distance: 8,
  });
  ctx.toneMapping("aces");
  ctx.exposure(0.95);

  // Slow breathing sweep so the instrument never looks frozen.
  const drift = 7 * Math.sin(d.getTime() * 0.00009);

  ctx.group({ rotationDeg: [0, drift, 0] }, () => {
    // Hour orbit — broad dial, twelve markers, the slow brass planet.
  ctx.group({ rotationDeg: [-48, 0, 8] }, () => {
    ctx.torus({ radius: 0.93, tube: 0.016, segments: 200, color: "#c19a5c", ...RING });
    const marks = [];
    for (let i = 0; i < 12; i++) {
      const a = (i / 12) * TAU;
      marks.push({
        position: [0.93 * Math.cos(a), 0.93 * Math.sin(a), 0],
        scale: [i % 3 === 0 ? 0.085 : 0.045, i % 3 === 0 ? 0.085 : 0.045, 0.06],
        rotationDeg: [0, 0, (a * 180) / Math.PI],
      });
    }
    ctx.instances("octahedron", marks, { color: "#dcb877", ...BRASS, roughness: 0.26 });
    const a = (hr / 12) * TAU;
    ctx.icosphere({
      radius: 0.062,
      position: [0.93 * Math.cos(a), 0.93 * Math.sin(a), 0],
      color: "#e9c584",
      ...BRASS,
      roughness: 0.22,
      segments: 3,
    });
  });

  // Minute orbit
  orbit(ctx, {
    tilt: [-14, 0, -32],
    radius: 0.69,
    tube: 0.013,
    ring: "#b08c50",
    angle: (min / 60) * TAU,
    size: 0.048,
    planet: "#cfd8e6",
  });

  // Second orbit — small, fast, glowing.
  orbit(ctx, {
    tilt: [44, 0, 22],
    radius: 0.46,
    tube: 0.010,
    ring: "#9d7c46",
    angle: (sec / 60) * TAU,
    size: 0.032,
    planet: "#ffe6c2",
    glow: "#ffb066",
  });

  // Core: a small hot star at the centre of the instrument.
  ctx.icosphere({
    radius: 0.118,
    position: [0, 0, 0],
    color: "#e0a25f",
    emissive: "#ff6a14",
    emissiveIntensity: 0.30,
    roughness: 0.30,
    metalness: 0.85,
    segments: 4,
    key: "core",
  });
  });
}

function Orrery() {
  const t = useSource("system.time");
  const digits = (t.timeHm || "--:--").split(":");
  const date = (t.dateDisplay || "").split("·");

  return (
    <div style={{ width: 340, height: 400, position: "relative" }}>
      <canvas3d width={340} height={400} draw={drawScene} />

      <div
        style={{
          position: "absolute",
          left: 0,
          right: 0,
          bottom: 0,
          paddingBottom: 20,
          display: "flex",
          flexDirection: "column",
          alignItems: "center",
          gap: 1,
        }}
      >
        <div style={{ display: "flex", flexDirection: "row", alignItems: "baseline", gap: 1 }}>
          <span
            style={{
              fontSize: 58,
              fontWeight: "light",
              letterSpacing: -2,
              lineHeight: 64,
              color: "#f8f2e7",
              textShadow: "0 1px 2px rgba(0,0,0,0.95), 0 6px 22px rgba(0,0,0,0.70)",
            }}
          >
            {digits[0]}
          </span>
          <span
            style={{
              fontSize: 40,
              fontWeight: "thin",
              color: "rgba(248,242,231,0.50)",
              textShadow: "0 1px 2px rgba(0,0,0,0.95), 0 4px 12px rgba(0,0,0,0.70)",
            }}
          >
            :
          </span>
          <span
            style={{
              fontSize: 58,
              fontWeight: "light",
              letterSpacing: 2,
              lineHeight: 64,
              color: "#f8f2e7",
              textShadow: "0 1px 2px rgba(0,0,0,0.95), 0 6px 22px rgba(0,0,0,0.70)",
            }}
          >
            {digits[1]}
          </span>
        </div>
        <span
          style={{
            fontSize: 10,
            fontWeight: "medium",
            letterSpacing: 3.2,
            color: "rgba(255,252,246,0.88)",
            textShadow: "0 1px 2px rgba(0,0,0,0.95), 0 3px 10px rgba(0,0,0,0.85)",
          }}
        >
          {(t.weekday || "").toUpperCase()} · {(date[1] || "").trim().toUpperCase()}
        </span>
      </div>
    </div>
  );
}

export default Orrery;
