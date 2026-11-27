// SYNTH//MARBLE — synthwave 80s x classical Greek bust, carved and rewired.
// All motion lives in WGSL (time uniform) so the JS scene can stay static.

const SKY_WGSL = `
fn sky(dir: vec3f) -> vec3f {
  let y = clamp(dir.y * 0.5 + 0.5, 0.0, 1.0);
  let top = vec3f(0.020, 0.012, 0.060);
  let bottom = vec3f(0.050, 0.015, 0.110);
  let base = mix(bottom, top, smoothstep(0.40, 1.0, y));
  let horizon = vec3f(0.90, 0.18, 0.55) * pow(1.0 - abs(dir.y), 6.0) * 0.55;
  let cyan = vec3f(0.05, 0.60, 1.00) * max(0.0, -dir.x) * 0.30;
  let magenta = vec3f(1.00, 0.10, 0.60) * max(0.0, dir.x) * 0.22;
  return base + horizon + cyan + magenta;
}
`;

const HEAD_WGSL = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let p = s.world_pos;
  let cpu = s.params[0].x;
  let mem = s.params[0].y;
  let rms = s.params[0].z;

  // weathered marble: fbm veining
  let n = fbm3(p * 8.5, 4);
  let vein = smoothstep(0.42, 0.86, abs(n));
  let marble = srgb_to_linear(vec3f(0.90, 0.86, 0.80)) * (0.84 + 0.16 * n);
  var col = mix(marble, srgb_to_linear(vec3f(0.30, 0.26, 0.34)), vein * 0.60);

  // the modification: right half is chromed circuitry, with a lit seam down the meridian
  let chrome = smoothstep(0.10, 0.20, p.x);
  o.metalness = chrome * 0.95;
  o.roughness = mix(0.62, 0.12, chrome);
  col = mix(col, srgb_to_linear(vec3f(0.92, 0.46, 0.72)), chrome * 0.60);

  let seam = 1.0 - smoothstep(0.0, 0.012, abs(p.x - 0.105));
  o.emissive += srgb_to_linear(vec3f(0.35, 0.95, 1.0)) * seam * (0.85 + 0.9 * sin(s.time * 2.4) * 0.5 + cpu * 0.7);

  // voronoi fracture network, brighter on the wired side, breathing with CPU load
  let v = voronoi3(p * 3.2 + vec3f(0.0, s.time * 0.03, 0.0));
  let edge = 1.0 - smoothstep(0.0, 0.022, v.y - v.x);
  let pulse = 0.45 + 0.55 * sin(s.time * 1.5 + p.y * 3.0);
  let crack = edge * mix(0.08, 0.55, chrome) * pulse * (0.40 + cpu * 0.9 + rms * 0.5);
  o.emissive += srgb_to_linear(vec3f(1.0, 0.10, 0.62)) * crack * 1.1;

  // horizontal data scanlines crawling up the chrome half
  let scan = smoothstep(0.93, 1.0, sin(p.y * 34.0 - s.time * 1.8) * 0.5 + 0.5);
  o.emissive += srgb_to_linear(vec3f(0.12, 0.85, 1.0)) * scan * chrome * (0.06 + mem * 0.16);

  // patina pooling at the base of the neck
  let patina = smoothstep(0.10, -0.25, p.y) * smoothstep(0.30, 0.0, abs(p.x));
  col = mix(col, srgb_to_linear(vec3f(0.16, 0.45, 0.42)), patina * 0.45);

  o.albedo = col;
  return o;
}
`;

const SUN_WGSL = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let d = (s.uv - vec2f(0.5, 0.5)) * 2.0;
  let r = length(d);
  let disc = 1.0 - smoothstep(0.88, 0.91, r);

  // hard horizontal gashes, widening toward the bottom
  let f = fract(s.uv.y * 9.0);
  let gapWidth = 0.16 + 0.40 * s.uv.y;
  let open = step(gapWidth, f);

  let hot = srgb_to_linear(vec3f(1.0, 0.62, 0.16));
  let core = srgb_to_linear(vec3f(1.0, 0.18, 0.30));
  let rim = srgb_to_linear(vec3f(0.95, 0.03, 0.55));
  let v = 1.0 - s.uv.y;
  let grad = mix(rim, mix(core, hot, smoothstep(0.55, 1.0, v)), smoothstep(0.20, 0.95, v));

  let amount = disc * open;
  o.albedo = vec3f(0.0);
  o.roughness = 1.0;
  o.metalness = 0.0;
  o.emissive = grad * amount * 1.45;
  o.alpha = clamp(amount * 1.4, 0.0, 1.0);
  return o;
}
`;

const GRID_WGSL = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let p = s.world_pos;
  let gx = abs(fract(p.x * 1.5) - 0.5);
  let gz = abs(fract(p.z * 1.5) - 0.5);
  let lx = 1.0 - smoothstep(0.0, 0.012, gx);
  let lz = 1.0 - smoothstep(0.0, 0.012, gz);
  let line = max(lx, lz);

  let dist = length(vec2f(p.x, p.z + 2.0));
  let fade = 1.0 - smoothstep(1.5, 10.0, dist);
  let pulse = 0.65 + 0.35 * sin(s.time * 1.1 - p.z * 1.2);

  let magenta = srgb_to_linear(vec3f(1.0, 0.10, 0.60));
  let cyan = srgb_to_linear(vec3f(0.10, 0.90, 1.0));
  let tint = mix(magenta, cyan, smoothstep(-3.0, 3.0, p.x));

  o.albedo = srgb_to_linear(vec3f(0.012, 0.006, 0.030));
  o.roughness = 0.55;
  o.metalness = 0.0;
  o.emissive = tint * line * fade * pulse * 1.9;
  o.alpha = 1.0;
  return o;
}
`;

const CURLS = (() => {
  const out = [];
  for (let ring = 0; ring < 4; ring++) {
    const phi = 0.28 + ring * 0.30;
    const count = 10 + ring * 3;
    for (let i = 0; i < count; i++) {
      const th = (i / count) * Math.PI * 2;
      const x = Math.sin(phi) * Math.cos(th) * 0.40 * 0.94 * 1.05;
      const z = Math.sin(phi) * Math.sin(th) * 0.40 * 1.00 * 1.05;
      const y = Math.cos(phi) * 0.40 * 1.10 * 1.05;
      if (z > 0.10) continue;
      out.push({
        position: [x, 0.58 + y, z - 0.02],
        scale: [0.085 + (ring % 2) * 0.02, 0.058, 0.100 + (ring % 2) * 0.025],
        rotation: [th, phi, 0.4],
        color: ring % 2 ? "#d7cbbc" : "#bdb0a1",
      });
    }
  }
  return out;
})();

const LAUREL = (() => {
  const out = [];
  for (let i = 0; i < 18; i++) {
    const a = (i / 18) * Math.PI * 2;
    const r = 0.305;
    out.push({
      position: [Math.sin(a) * r, 0.795 + Math.sin(a * 2) * 0.012, Math.cos(a) * r * 1.02],
      rotation: [0.35, a + Math.PI / 2, 0.55],
      scale: i % 2 === 0 ? [0.110, 0.038, 0.190] : [0.090, 0.032, 0.155],
      color: i % 2 === 0 ? "#f2c46a" : "#c9a24e",
    });
  }
  return out;
})();

const SHARDS = [  { position: [-0.62, 0.94, 0.10], rotation: [0.4, 0.3, 0.7], scale: 0.05 },
  { position: [0.66, 0.86, -0.06], rotation: [0.2, 0.9, 0.1], scale: 0.04 },
  { position: [0.58, 0.20, 0.18], rotation: [0.8, 0.2, 0.5], scale: 0.035 },
  { position: [-0.70, 0.34, -0.10], rotation: [0.1, 0.6, 0.9], scale: 0.03 },
  { position: [-0.30, 1.10, -0.20], rotation: [0.7, 0.1, 0.2], scale: 0.032 },
  { position: [0.34, 1.16, 0.06], rotation: [0.3, 0.4, 0.8], scale: 0.028 },
];

export default function SynthMarble() {
  const time = useSource("system.time");
  const cpu = useSource("system.cpu");
  const mem = useSource("system.memory");
  const fft = useSource("audio.fft");
  const vol = useSource("audio.volume");
  const mute = useAction("mute");

  const cpuPct = Math.max(0, Math.min(100, Number(cpu.usage || 0)));
  const memPct = Math.max(0, Math.min(100, Number(mem.usagePercent || 0)));
  const rms = Math.max(0, Math.min(1, Number(fft.rms || 0)));
  const bands = fft.bands && fft.bands.length ? fft.bands : new Array(16).fill(0);
  const volPct = Math.round(Math.max(0, Math.min(1, Number(vol.scalar || 0))) * 100);
  const muted = !!vol.muted;
  const clock = time.timeHm || "--:--";

  const drawScene = (ctx) => {
    ctx.clear(null);
    ctx.camera([0.95, 0.74, 3.05], [0, 0.30, 0], { fov: 35 });
    ctx.environment({ wgsl: SKY_WGSL, intensity: 0.8 });
    ctx.toneMapping("aces");
    ctx.exposure(0.92);
    ctx.bloom({ threshold: 1.0, strength: 0.55, radius: 0.62 });

    ctx.light("directional", { position: [3.6, 5.0, 3.4], intensity: 2.1, color: "#fff0dd", castShadow: true, shadowMapSize: 1024, shadowRadius: 2 });
    ctx.light("directional", { position: [-3.8, 1.8, -1.6], intensity: 3.2, color: "#63f4ff" });
    ctx.light("directional", { position: [0.4, 2.2, -4.0], intensity: 1.4, color: "#b06bff" });
    ctx.light("point", { position: [0, -0.25, 2.2], intensity: 5.0, color: "#ff3fa4", distance: 7 });
    ctx.ambient("#2a2050", 0.28);

    // --- behind: sun disc, halo ring, neon horizon
    ctx.plane({
      key: "sun",
      width: 2.02, height: 2.02,
      position: [0, 0.50, -2.3],
      material: { wgsl: SUN_WGSL, transparent: true, opacity: 1.0, side: "double" },
    });

    ctx.ring({
      key: "halo",
      innerRadius: 1.045, radius: 1.075,
      segments: 128,
      position: [0, 0.62, -1.92],
      material: { color: "#ff2d95", emissive: "#ff2d95", emissiveIntensity: 2.4, roughness: 0.4, side: "double" },
    });

    ctx.box({
      key: "horizon",
      width: 9.0, height: 0.008, depth: 0.008,
      position: [0, -0.70, -1.6],
      material: { color: "#6ff6ff", emissive: "#6ff6ff", emissiveIntensity: 2.6, roughness: 0.4 },
    });

    // --- floor grid
    ctx.plane({
      key: "grid",
      width: 26, height: 26,
      rotation: [-Math.PI / 2, 0, 0],
      position: [0, -0.72, -2.0],
      receiveShadow: true,
      material: { wgsl: GRID_WGSL, side: "double", roughness: 0.8 },
    });

    // --- bust: pedestal-less neck, cranium, jaw, nose
    ctx.cylinder({
      key: "bust",
      radius: 0.30, height: 0.24, segments: 48,
      position: [0, -0.20, 0], scale: [1, 1, 0.62],
      castShadow: true, receiveShadow: true,
      material: { color: "#bdb4a7", roughness: 0.82, metalness: 0.02 },
    });
    ctx.torus({
      key: "plinth-ring",
      radius: 0.295, tube: 0.010, segments: 64,
      position: [0, -0.305, 0], rotation: [Math.PI / 2, 0, 0], scale: [1, 0.62, 1],
      material: { color: "#6ff6ff", emissive: "#6ff6ff", emissiveIntensity: 2.6, roughness: 0.4 },
    });
    ctx.cylinder({
      key: "neck",
      radius: 0.125, height: 0.4, segments: 40,
      position: [0, 0.02, 0.0],
      castShadow: true, receiveShadow: true,
      material: { color: "#d3cabd", roughness: 0.65, metalness: 0.05, wgsl: HEAD_WGSL, uniforms: [cpuPct / 100, memPct / 100, rms, 0] },
    });
    ctx.torus({
      key: "fracture",
      radius: 0.132, tube: 0.007, segments: 64,
      position: [0, 0.175, 0], rotation: [Math.PI / 2, 0, 0],
      material: { color: "#ff3fa4", emissive: "#ff3fa4", emissiveIntensity: 3.0, roughness: 0.3 },
    });
    ctx.icosphere({
      key: "jaw",
      radius: 0.295, segments: 3,
      position: [0, 0.325, 0.05], scale: [0.90, 0.90, 0.97],
      castShadow: true, receiveShadow: true,
      material: { color: "#d8cfc2", roughness: 0.6, wgsl: HEAD_WGSL, uniforms: [cpuPct / 100, memPct / 100, rms, 0] },
    });
    ctx.icosphere({
      key: "skull",
      radius: 0.365, segments: 4,
      position: [0, 0.585, -0.02], scale: [0.90, 1.08, 1.00],
      castShadow: true, receiveShadow: true,
      material: { color: "#ded5c8", roughness: 0.55, metalness: 0.05, wgsl: HEAD_WGSL, uniforms: [cpuPct / 100, memPct / 100, rms, 0] },
    });

    // nose wedge
    ctx.cone({
      key: "nose",
      radius: 0.092, height: 0.32, segments: 28,
      position: [0, 0.475, 0.32], rotation: [Math.PI / 2, 0, 0],
      castShadow: true,
      material: { color: "#d9d0c3", roughness: 0.55, wgsl: HEAD_WGSL, uniforms: [cpuPct / 100, memPct / 100, rms, 0] },
    });
    // nose bridge
    ctx.box({
      key: "bridge",
      width: 0.075, height: 0.18, depth: 0.10,
      position: [0, 0.55, 0.30], rotation: [-0.12, 0, 0],
      castShadow: true,
      material: { color: "#d9d0c3", roughness: 0.55, wgsl: HEAD_WGSL, uniforms: [cpuPct / 100, memPct / 100, rms, 0] },
    });
    // brow ridge
    ctx.box({
      key: "brow",
      width: 0.31, height: 0.035, depth: 0.12,
      position: [0, 0.675, 0.32], rotation: [0.10, 0, 0.02],
      castShadow: true,
      material: { color: "#cfc5b6", roughness: 0.62, wgsl: HEAD_WGSL, uniforms: [cpuPct / 100, memPct / 100, rms, 0] },
    });
    // chin
    ctx.icosphere({
      key: "chin",
      radius: 0.115, segments: 2,
      position: [0, 0.185, 0.235], scale: [1.15, 0.85, 0.95],
      castShadow: true,
      material: { color: "#d8cfc2", roughness: 0.6, wgsl: HEAD_WGSL, uniforms: [cpuPct / 100, memPct / 100, rms, 0] },
    });
    // ears
    ctx.icosphere({ key: "ear-l", radius: 0.085, segments: 2, position: [-0.355, 0.545, 0.01], scale: [0.55, 1.1, 0.9], castShadow: true, material: { color: "#d5cabb", roughness: 0.6, wgsl: HEAD_WGSL, uniforms: [cpuPct / 100, memPct / 100, rms, 0] } });
    ctx.icosphere({ key: "ear-r", radius: 0.085, segments: 2, position: [0.355, 0.545, 0.01], scale: [0.55, 1.1, 0.9], castShadow: true, material: { color: "#d5cabb", roughness: 0.6, wgsl: HEAD_WGSL, uniforms: [cpuPct / 100, memPct / 100, rms, 0] } });
    // eyes: one hollow marble socket, one rewired neon lens
    ctx.icosphere({ key: "eye-l", radius: 0.064, segments: 2, position: [-0.128, 0.618, 0.345], material: { color: "#241d2c", roughness: 0.95, metalness: 0.0 } });
    ctx.icosphere({ key: "eye-r", radius: 0.054, segments: 2, position: [0.128, 0.618, 0.352], material: { color: "#ff2d95", emissive: "#ff2d95", emissiveIntensity: 5.0, roughness: 0.2, metalness: 0.4 } });

    // hair curls
    ctx.instances("icosphere", CURLS, {
      key: "curls",
      segments: 2,
      castShadow: true,
      material: { color: "#e6dccd", roughness: 0.78, metalness: 0.02 },
    });

    // laurel wreath, cast in gold and wired with a faint current
    ctx.instances("octahedron", LAUREL, {
      key: "laurel",
      castShadow: true,
      material: { color: "#e8bd63", metalness: 0.85, roughness: 0.28, emissive: "#ffb347", emissiveIntensity: 0.45 },
    });

    // floating data shards
    ctx.instances("octahedron", SHARDS, {
      key: "shards",
      material: { color: "#7ff8ff", emissive: "#3fe6ff", emissiveIntensity: 2.2, roughness: 0.25, metalness: 0.8 },
    });
  };

  const drawBars = (ctx) => {
    const v = [];
    for (let i = 0; i < 16; i++) {
      const band = Number(bands[i] || 0);
      v.push(Math.max(0.03, Math.min(1, band * 1.35)));
    }
    ctx.bars(0, 0, 340, 44, v, { fill: "#ff2d95", gap: 3, radius: 2 });
    ctx.line(0, 45, 340, 45, { stroke: "rgba(111,246,255,0.55)", width: 1 });
  };

  return (
    <div style={{ width: 380, height: 500, position: "relative", display: "flex", flexDirection: "column", background: "transparent" }}>
      <canvas3d width={380} height={500} draw={drawScene} style={{ position: "absolute", left: 0, top: 0, width: 380, height: 500 }} />
      <div style={{ position: "absolute", left: 0, top: 0, width: 380, height: 92, background: "linear-gradient(to bottom, rgba(6,2,16,0.72) 0%, rgba(6,2,16,0.30) 55%, rgba(6,2,16,0) 100%)" }} />
      <div style={{ position: "absolute", left: 0, bottom: 0, width: 380, height: 158, background: "linear-gradient(to top, rgba(6,2,16,0.94) 0%, rgba(6,2,16,0.68) 40%, rgba(6,2,16,0) 100%)" }} />

      <div style={{ position: "absolute", left: 20, top: 18, display: "flex", flexDirection: "column", gap: 3 }}>
        <span style={{ fontFamily: "Consolas", fontSize: 12, fontWeight: "bold", letterSpacing: 5, color: "#ff6ec7", textShadow: "0 0 10px rgba(255,45,149,0.9), 0 1px 3px rgba(0,0,0,0.85)" }}>ΑΠΟΛΛΩΝ</span>
        <span style={{ fontFamily: "Consolas", fontSize: 8, letterSpacing: 3, color: "#8ff6ff", opacity: 0.9, textShadow: "0 1px 3px rgba(0,0,0,0.9)" }}>SYNTH//MARBLE · 2099</span>
      </div>

      <div
        onClick={() => mute()}
        style={{ position: "absolute", right: 20, top: 18, display: "flex", flexDirection: "row", alignItems: "center", gap: 6, paddingTop: 4, paddingBottom: 4, paddingLeft: 8, paddingRight: 8, borderWidth: 1, borderColor: muted ? "rgba(255,45,149,0.9)" : "rgba(111,246,255,0.55)", borderRadius: 2, background: "rgba(10,4,22,0.35)" }}
      >
        <span style={{ fontFamily: "Consolas", fontSize: 8, letterSpacing: 2, color: muted ? "#ff5ec4" : "#8ff6ff", textShadow: "0 0 8px rgba(0,0,0,0.9)" }}>{muted ? "AUDIO OFF" : "AUDIO ON"}</span>
        <span style={{ fontFamily: "Consolas", fontSize: 8, letterSpacing: 1, color: "#ffd166", textShadow: "0 0 8px rgba(0,0,0,0.9)" }}>{volPct}%</span>
      </div>

      <div style={{ position: "absolute", left: 20, bottom: 74, display: "flex", flexDirection: "column", gap: 4 }}>
        <span style={{ fontFamily: "Consolas", fontSize: 9, letterSpacing: 1.5, color: "#9af7ff", textShadow: "0 1px 3px rgba(0,0,0,0.9)" }}>CPU {cpuPct.toFixed(0)}% · CORES {Number(cpu.coreCount || 0)}</span>
        <span style={{ fontFamily: "Consolas", fontSize: 9, letterSpacing: 1.5, color: "#9af7ff", textShadow: "0 1px 3px rgba(0,0,0,0.9)" }}>MARBLE {memPct.toFixed(0)}% · {Number(mem.usedGb || 0).toFixed(0)}/{Number(mem.totalGb || 0).toFixed(0)} GB</span>
        <span style={{ fontFamily: "Consolas", fontSize: 9, letterSpacing: 1.5, color: "#ff8fd2", textShadow: "0 1px 3px rgba(0,0,0,0.9)" }}>RMS {rms.toFixed(2)} · WAVE 16B</span>
      </div>

      <div style={{ position: "absolute", right: 20, bottom: 72, display: "flex", flexDirection: "column", alignItems: "flex-end", gap: 1 }}>
        <span style={{ fontFamily: "Consolas", fontSize: 34, fontWeight: "bold", letterSpacing: 2, color: "#ffe9f7", textShadow: "0 0 14px rgba(255,45,149,0.85), 0 0 34px rgba(255,45,149,0.5), 0 2px 4px rgba(0,0,0,0.9)" }}>{clock}</span>
        <span style={{ fontFamily: "Consolas", fontSize: 8, letterSpacing: 3, color: "#ff9ee0", textShadow: "0 1px 3px rgba(0,0,0,0.9)" }}>{time.weekdayShort || ""} · {time.dateDisplay || ""}</span>
      </div>

      <canvas width={340} height={46} draw={drawBars} style={{ position: "absolute", left: 20, bottom: 14, width: 340, height: 46 }} />
    </div>
  );
}
