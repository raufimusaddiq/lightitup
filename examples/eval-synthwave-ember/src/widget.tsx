export default function Widget() {
  const t = useSource("system.time") as any;
  const cpu = useSource("system.cpu") as any;
  const fft = useSource("audio.fft") as any;
  const unixMs: number = (t && t.unixMs) || Date.now();
  const sec = unixMs * 0.001;
  const cpuUsage = cpu ? cpu.usage * 0.01 : 0.28;
  const bands: number[] = (fft && fft.bands) ? fft.bands : [0.12,0.22,0.31,0.19,0.11,0.14,0.09,0.06,0.1,0.05,0.09,0.18,0.12,0.08,0.05,0.07];
  const bass = bands[0]*0.6 + bands[1]*0.4;
  const mid = bands[3]*0.5 + bands[4]*0.5;
  const peak = fft ? fft.peak : 0.2;
  const rms = fft ? fft.rms : 0.14;
  const clock = (t && t.timeHm) ? t.timeHm : "00:00";
  const dateDisplay = (t && t.dateDisplay) ? t.dateDisplay : "";

  // WGSL chunks — fixed: Surface has no emissiveIntensity, only emissive vec3f
  const bustWgsl = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let cell = floor(s.world_pos * 2.3);
  let h = hash33(cell);
  let vn = voronoi2(s.uv * 3.0);
  let crackMask = 1.0 - smoothstep(0.01, 0.09, vn.x);
  let veinN = value_noise2(s.uv * 3.5 + vec2f(s.time*0.08, 0.0));
  let fres = pow(1.0 - clamp(dot(o.normal, s.view_dir), 0.0, 1.0), 3.0);
  let iri = vec3f(0.7 + fres*0.8, 0.35 + fres*0.4, 0.95);
  let chrome = vec3f(0.88, 0.9, 0.95) * 0.78 + iri * 0.42;
  let isVein = smoothstep(0.42, 0.48, crackMask) * (0.8 + 0.5*sin(s.uv.x*12.0 + s.time));
  let audioPulse = s.params[0].x * 4.5 + s.params[1].x * 2.0 + s.params[2].x * 1.0;
  o.albedo = mix(chrome, vec3f(0.1, 0.05, 0.18), 0.08);
  o.albedo += vec3f(value_noise3(s.world_pos * 3.0) * 0.08);
  o.metalness = 0.88;
  o.roughness = 0.28 + veinN * 0.15 - isVein * 0.1;
  let cyanPink = mix(vec3f(1.0,0.18,0.6), vec3f(0.15,0.95,1.0), step(0.5, h.x));
  o.emissive = cyanPink * isVein * (1.8 + audioPulse * 1.3);
  return o;
}
`;

  const hairWgsl = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let u = s.uv.x * 6.0 + s.time*0.12;
  let wave = sin(u + s.world_pos.y*4.0)*0.04;
  let fres = pow(1.0 - clamp(dot(o.normal, s.view_dir), 0.0, 1.0), 2.5);
  let gap = value_noise2(s.uv*5.0);
  let emiss = step(0.72, gap) * 0.8;
  o.albedo = vec3f(0.06 + fres*0.08, 0.05, 0.08);
  o.roughness = 0.65 + wave*0.5;
  o.metalness = 0.15;
  o.emissive = vec3f(1.0,0.18,0.68) * emiss * (1.0 + s.params[0].x*3.5);
  return o;
}
`;

  const gridWgsl = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let uv = s.uv * 18.0;
  let gv = fract(uv) - 0.5;
  let lw = 0.035;
  let lx = 1.0 - step(lw, abs(gv.x));
  let ly = 1.0 - step(lw, abs(gv.y));
  let line = max(lx, ly);
  let dist = length(s.world_pos.xz);
  let fade = 1.0 - smoothstep(0.0, 5.5, dist);
  let pulse = s.time * 1.2;
  let run = sin(s.world_pos.z * 3.0 - pulse) * 0.08 + 1.0;
  let emiss = vec3f(0.98, 0.16, 0.58) * line * fade * run * (0.9 + s.params[0].x * 2.5);
  o.emissive = emiss;
  o.albedo = vec3f(0.04, 0.03, 0.1) * (1.0 - line * 0.9);
  o.roughness = 0.9;
  return o;
}
`;

  const sunWgsl = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let v = s.uv.y;
  let top = mix(vec3f(1.0, 0.6, 0.15), vec3f(1.0, 0.15, 0.55), smoothstep(0.0, 0.65, v));
  let bandFreq = 28.0;
  let b = sin(v * bandFreq + 0.5);
  let gapMask = step(0.45, b) * step(v, 0.82) * smoothstep(0.3, 0.85, v);
  let d = length(s.uv - vec2f(0.5, 0.5));
  let circleMask = 1.0 - smoothstep(0.46, 0.51, d);
  o.emissive = top * circleMask * (1.0 - gapMask * 0.92) * 1.2;
  o.albedo = vec3f(0.0);
  return o;
}
`;

  return (
    <div style={{ width: 360, height: 520, display: "flex", flexDirection: "column", position: "relative" }}>
      <canvas3d
        width={360}
        height={520}
        draw={(ctx: any) => {
          ctx.clear(null);
          const hoverY = Math.sin(sec * 0.6) * 0.06 + cpuUsage * 0.05;
          const spinY = sec * 0.18;

          ctx.camera([0, 0.2 + hoverY, 4.2], [0, 0.25, 0], { fov: 32 });

          ctx.environment({
            wgsl: `
fn sky(dir: vec3f) -> vec3f {
  let d = normalize(dir);
  let y = d.y;
  let t = clamp(y * 0.5 + 0.5, 0.0, 1.0);
  let nightTop = vec3f(0.04, 0.02, 0.18);
  let sunsetA = vec3f(0.95, 0.18, 0.55);
  let sunsetB = vec3f(0.95, 0.45, 0.12);
  var col = mix(sunsetA, sunsetB, pow(1.0 - t, 1.6));
  col = mix(nightTop, col, pow(t, 0.9));
  let horizon = exp(-pow(y - 0.08, 2.0) * 90.0) * 0.9;
  col += vec3f(1.0, 0.18, 0.68) * horizon;
  let sunDir = vec3f(0.0, 0.35, -1.0);
  let sunDot = dot(d, normalize(sunDir));
  let sun = smoothstep(0.985, 0.992, sunDot);
  col += vec3f(1.0, 0.55, 0.15) * sun * 2.2;
  if (sun > 0.01) {
    let su = d.y;
    let stripe = sin((su - 0.28) * 55.0) * 0.5 + 0.5;
    let mask = step(0.55, stripe) * step(su, 0.38);
    col *= 1.0 - mask * 0.9 * sun;
  }
  return col * 1.8;
}
`,
            intensity: 0.85,
            background: false,
          });

          ctx.light("directional", { position: [2.5, 4, 2.5], intensity: 2.4, color: "#ffe0ff", castShadow: true, shadowMapSize: 1024, shadowRadius: 2.5 });
          ctx.light("point", { position: [-1.8, 0.8, 1.5], intensity: 2.5 + bass * 12.0, color: "#ff2a9a", distance: 6 });
          ctx.light("point", { position: [1.8, 0.2, 1.2], intensity: 1.5 + mid * 6.0, color: "#2af7ff", distance: 6 });
          ctx.ambient("#9a6cff", 0.18 + cpuUsage * 0.2);
          ctx.toneMapping("neutral");
          ctx.exposure(1.15);
          ctx.bloom({ threshold: 0.9, strength: 0.55 + bass * 0.6, radius: 0.55 });

          ctx.group({ position: [0, -1.25 + hoverY * 0.2, 0] }, () => {
            ctx.plane({ rotation: [-Math.PI / 2, 0, 0], width: 12, height: 12, color: "#0a0620", roughness: 0.18, metalness: 0.4, receiveShadow: true });
            ctx.plane({ rotation: [-Math.PI / 2, 0, 0.001], position: [0, 0.005, 0], width: 10, height: 10, color: "#0a0620", roughness: 0.9, wgsl: gridWgsl, uniforms: [bass, mid, peak, rms] });
          });

          ctx.group({ position: [0, 0.9, -2.2] }, () => {
            ctx.plane({ width: 1.85, height: 1.85, color: "#000000", emissive: "#ff5599", emissiveIntensity: 1.1, wgsl: sunWgsl });
          });

          const pedY = -0.68 + hoverY * 0.4;
          ctx.group({ position: [0, pedY, 0], rotation: [0, spinY * 0.15, 0] }, () => {
            ctx.box({ position: [0, -0.28, 0], width: 1.15, height: 0.18, depth: 1.15, color: "#101018", roughness: 0.85, metalness: 0.25, receiveShadow: true });
            ctx.box({ position: [0, -0.225, 0], width: 1.18, height: 0.04, depth: 1.18, color: "#0a0a14", emissive: "#2af7ff", emissiveIntensity: 0.9 + bass * 3.0 });
            ctx.cylinder({ position: [0, -0.02, 0], radius: 0.45, height: 0.38, color: "#14141e", roughness: 0.75, metalness: 0.3, receiveShadow: true });
            ctx.cylinder({ position: [0, 0.22, 0], radius: 0.56, height: 0.08, color: "#1a1a28", roughness: 0.6, metalness: 0.35 });
            ctx.torus({ position: [0, 0.14, 0], rotation: [Math.PI/2, 0, 0], radius: 0.48, tube: 0.018, emissive: "#ff3b9d", emissiveIntensity: 1.2 + bass * 4.0, color: "#000000" });
          });

          ctx.group({ position: [0, 0.42 + hoverY, 0], rotation: [0, spinY * 0.35, 0] }, () => {
            ctx.sphere({ position: [0, 0.52, 0], radius: 0.58, wgsl: bustWgsl, uniforms: [bass, mid, peak, rms], castShadow: true });
            ctx.box({ position: [0, 0.12, 0.14], width: 0.62, height: 0.5, depth: 0.56, wgsl: bustWgsl, uniforms: [bass, mid, peak, rms], castShadow: true });
            ctx.box({ position: [0, 0.36, 0.56], width: 0.14, height: 0.52, depth: 0.16, wgsl: bustWgsl, uniforms: [bass, mid, peak, rms] });
            ctx.sphere({ position: [0, 0.14, 0.62], radius: 0.12, wgsl: bustWgsl, uniforms: [bass, mid, peak, rms] });
            ctx.box({ position: [0, 0.56, 0.38], width: 0.66, height: 0.14, depth: 0.18, wgsl: bustWgsl, uniforms: [bass, mid, peak, rms] });
            ctx.sphere({ position: [-0.18, 0.44, 0.44], radius: 0.16, color: "#08080d", roughness: 0.9, metalness: 0.05 });
            ctx.sphere({ position: [0.18, 0.44, 0.44], radius: 0.16, color: "#08080d", roughness: 0.9, metalness: 0.05 });
            ctx.sphere({ position: [-0.18, 0.44, 0.48], radius: 0.048, emissive: "#ff2aa0", emissiveIntensity: 3.5 + peak * 10.0, color: "#000000" });
            ctx.sphere({ position: [0.18, 0.44, 0.48], radius: 0.048, emissive: "#2af7ff", emissiveIntensity: 3.5 + peak * 10.0, color: "#000000" });
            ctx.box({ position: [-0.18, 0.44, 0.58], width: 0.02, height: 0.02, depth: 0.22, emissive: "#ff2a9a", emissiveIntensity: 1.8 + bass * 6.0, color: "#ff2a9a" });
            ctx.box({ position: [0.18, 0.44, 0.58], width: 0.02, height: 0.02, depth: 0.22, emissive: "#2af7ff", emissiveIntensity: 1.8 + bass * 5.0, color: "#2af7ff" });

            const hairPos: any = [[-0.25,0.78,-0.06],[0.22,0.80,-0.05],[0,0.88,0.02],[-0.18,0.72,0.18],[0.2,0.74,0.16],[-0.32,0.58,0.08],[0.32,0.60,0.08],[0,0.72,0.28]];
            for (let p of hairPos) {
              ctx.icosphere({ position: p as any, radius: 0.18, wgsl: hairWgsl, uniforms: [bass, 0, peak, 0], segments: 2 });
            }
            ctx.torus({ position: [0, 0.72, 0], rotation: [Math.PI/2 + 0.1, 0.2, 0], radius: 0.62, tube: 0.04, color: "#0c0c16", roughness: 0.7, wgsl: hairWgsl, uniforms: [bass, mid, peak, rms] });
            ctx.torus({ position: [0, 0.78, 0], rotation: [Math.PI/2, 0, 0], radius: 0.55, tube: 0.01, emissive: "#7a6cff", emissiveIntensity: 1.4 + mid * 3.0, color: "#000000" });

            const chipTime = sec * 0.9;
            ctx.group({ position: [0.62 + Math.sin(chipTime)*0.04, 0.55 + Math.cos(chipTime*1.3)*0.08, 0.15], rotation: [chipTime*0.6, chipTime*0.8, chipTime*0.3] }, () => {
              ctx.octahedron({ radius: 0.11, wgsl: bustWgsl, uniforms: [bass, mid, peak, 0] });
            });

            ctx.cylinder({ position: [0, -0.18, 0], radius: 0.25, height: 0.55, wgsl: bustWgsl, uniforms: [bass, mid, peak, rms], castShadow: true });
            ctx.torus({ position: [0, 0.46, 0.46], rotation: [Math.PI/2, 0, 0], radius: 0.41, tube: 0.006, emissive: "#ff3b9d", emissiveIntensity: 2.0 + mid * 4.0, color: "#000000" });
          });
        }}
      />

      <div style={{ position: "absolute", top: 22, left: 0, right: 0, display: "flex", flexDirection: "column", alignItems: "center", gap: 2 }}>
        <span style={{ color: "#ffe6f7", fontSize: 11, letterSpacing: 3.5, fontWeight: 800, textShadow: "0 0 12px rgba(255,60,180,0.9), 0 1px 2px rgba(0,0,0,0.9)" }}>APOLLO :. RE-WIRED</span>
        <span style={{ color: "#7efffd", fontSize: 9, letterSpacing: 2, textShadow: "0 0 8px rgba(42,247,255,0.9)" }}>SYNTHWAVE // 65_CHROME_BUST</span>
      </div>

      <div style={{ position: "absolute", bottom: 28, left: 16, display: "flex", flexDirection: "column", gap: 6 }}>
        <div style={{ display: "flex", flexDirection: "row", gap: 8, alignItems: "flex-end" }}>
          <span style={{ color: "#fff", fontSize: 28, fontWeight: 800, letterSpacing: -0.5, lineHeight: 1, textShadow: "0 0 18px rgba(255,50,160,0.8), 0 2px 8px rgba(0,0,0,0.95)" }}>{clock}</span>
          <span style={{ color: "#ff7bc8", fontSize: 10, letterSpacing: 1.5, marginBottom: 3, textShadow: "0 0 10px rgba(255,60,180,0.8)" }}>{dateDisplay}</span>
        </div>
        <div style={{ display: "flex", flexDirection: "row", gap: 5, alignItems: "center" }}>
          {bands.slice(0,12).map((b: number, i: number) => (
            <div key={i} style={{ width: 4, height: 2 + b * 18, background: i % 2 == 0 ? "#ff2a9a" : "#2af7ff", borderRadius: 2, opacity: 0.7 + b * 0.5, boxShadow: `0 0 ${4+b*8}px ${i%2==0?"rgba(255,42,162,0.9)":"rgba(42,247,255,0.9)"}` }} />
          ))}
        </div>
      </div>

      <div style={{ position: "absolute", bottom: 26, right: 16, display: "flex", flexDirection: "column", gap: 2, alignItems: "flex-end" }}>
        <span style={{ color: "#8affff", fontSize: 8, letterSpacing: 1.8, textShadow: "0 1px 3px rgba(0,0,0,0.9), 0 0 8px rgba(42,247,255,0.8)" }}>CPU {(cpuUsage*100).toFixed(0)}% // {(rms*100).toFixed(0)} RMS</span>
        <span style={{ color: "#ff9ed8", fontSize: 7, letterSpacing: 1.2, textShadow: "0 1px 2px rgba(0,0,0,0.9)" }}>EMISSIVE CRACK MOD v0.1</span>
        <div style={{ width: 48, height: 2, background: "rgba(255,255,255,0.15)", borderRadius: 1, marginTop: 4, overflow: "hidden" }}>
          <div style={{ width: `${Math.round(cpuUsage*100)}%`, height: 2, background: "linear-gradient(90deg,#ff2a9a,#2af7ff)", boxShadow: "0 0 6px rgba(42,247,255,0.8)" }} />
        </div>
      </div>
    </div>
  );
}
