export default function NeonOracle() {
  const time = useSource("system.time");
  return <div style={{ width: 360, height: 520, display: "flex", flexDirection: "column", position: "relative", alignItems: "center" }}>
    <canvas3d width={360} height={430} draw={(ctx) => {
      ctx.clear(null);
      ctx.camera([1.05, 1.05, 7.3], [0, 0.05, 0], { fov: 34 });
      ctx.ambient("#b7a4ff", 0.52);
      ctx.light("directional", { position: [-3, 4, 4], target: [0, 0, 0], color: "#ffb77c", intensity: 3.1 });
      ctx.light("point", { position: [2.3, 1.5, 1.5], color: "#ff38d1", intensity: 34, distance: 8 });
      ctx.light("point", { position: [-2, 0.5, -1.5], color: "#30dfff", intensity: 28, distance: 7 });
      ctx.environment({ wgsl: `fn sky(dir: vec3f) -> vec3f { let band = exp(-abs(dir.y + 0.05) * 9.0); return vec3f(0.12,0.025,0.22) + band * vec3f(0.7,0.08,0.4) + max(dir.y,0.0)*vec3f(0.22,0.3,0.65); }`, intensity: 0.65 });
      ctx.bloom({ threshold: 1.15, strength: 0.32, radius: 0.45 });
      ctx.toneMapping("aces");
      ctx.lathe([[0.48,-1.65],[0.62,-1.57],[0.56,-1.48],[0.34,-1.42],[0.25,-1.2],[0.22,-0.98]], { color: "#d5c7b3", roughness: 0.36, metalness: 0.12, segments: 64 });
      ctx.lathe([[0.48,-1.72],[0.7,-1.72],[0.74,-1.62],[0.56,-1.55],[0.42,-1.58]], { color: "#211a38", roughness: 0.3, metalness: 0.75, segments: 64, emissive: "#40135f", emissiveIntensity: 0.25 });
      const rings = [[-0.95,0.34,0.2],[-0.78,0.43,0.29],[-0.48,0.5,0.37],[-0.12,0.49,0.4],[0.25,0.45,0.38],[0.58,0.38,0.32],[0.82,0.28,0.23],[0.94,0.16,0.14]].map(([y,rx,rz]) => Array.from({length:24},(_,i) => { const a=i*Math.PI*2/24; const x=rx*Math.cos(a); const z=rz*Math.sin(a); const brow=(y>0.18&&y<0.34&&z>0)?0.035*Math.cos(a*2):0; return [x,y,z+brow]; }));
      ctx.loft(rings, { color: "#e4d6c1", roughness: 0.43, metalness: 0.06, segments: 32, capBottom: true, capTop: true, castShadow: true });
      ctx.sphere({ position: [0,-0.02,0.375], scale: [0.075,0.045,0.035], color: "#402a32", roughness: 0.65 });
      ctx.sphere({ position: [-0.19,0.25,0.355], scale: [0.105,0.042,0.055], color: "#46333c", roughness: 0.55 });
      ctx.sphere({ position: [0.19,0.25,0.355], scale: [0.105,0.042,0.055], color: "#46333c", roughness: 0.55 });
      ctx.sphere({ position: [0,0.08,0.39], scale: [0.09,0.17,0.1], color: "#d7c6b1", roughness: 0.42 });
      ctx.sphere({ position: [0,0.015,0.47], scale: [0.12,0.07,0.075], color: "#d7c6b1", roughness: 0.42 });
      ctx.tube([[-0.31,0.18,0.3],[-0.18,0.22,0.37],[0,0.2,0.4],[0.18,0.22,0.37],[0.31,0.18,0.3]], [0.035,0.04,0.045,0.04,0.035], { color: "#8b6570", roughness: 0.5 });
      ctx.tube([[0,0.87,0.05],[0,1.02,0.04],[0,1.16,0.02],[0.08,1.27,0]], [0.15,0.14,0.1,0.025], { color: "#d8c8ac", roughness: 0.48, radialSegments: 12 });
      ctx.tube([[0.05,1.03,0],[0.25,1.14,0],[0.43,1.1,0],[0.55,0.93,0.02],[0.52,0.76,0.04]], [0.045,0.04,0.035,0.027,0.008], { color: "#f638d1", emissive: "#ff22c8", emissiveIntensity: 1.6, radialSegments: 10 });
      ctx.tube([[-0.02,1.04,0],[ -0.24,1.15,0],[-0.43,1.1,0],[-0.55,0.93,0.02],[-0.52,0.76,0.04]], [0.045,0.04,0.035,0.027,0.008], { color: "#36dff5", emissive: "#20dfff", emissiveIntensity: 1.4, radialSegments: 10 });
      for (let i=0;i<7;i++) {
        const x = -0.29 + i*0.096;
        ctx.extrude([[x,0.9],[x+0.11,0.97],[x+0.07,1.1],[x+0.015,1.04]], 0.035, { position: [0,0,0.02], color: i%2 ? "#d9b879" : "#f0dba9", metalness: 0.7, roughness: 0.25 });
      }
      ctx.torus({ position: [0,0.07,-0.15], rotation: [0.25,0,0], radius: 0.83, tube: 0.012, color: "#fa39d0", emissive: "#fb25ca", emissiveIntensity: 1.8, metalness: 0.2 });
      ctx.torus({ position: [0,0.07,-0.17], rotation: [0.25,0,0], radius: 0.93, tube: 0.008, color: "#26dcf4", emissive: "#16cdef", emissiveIntensity: 1.4 });
    }} />
    <div style={{ position: "absolute", top: 398, left: 0, width: 360, height: 116, display: "flex", flexDirection: "column", alignItems: "center", justifyContent: "center", textShadow: "0 2px 5px rgba(0,0,0,0.95)" }}>
      <span style={{ color: "#ff71dd", fontSize: 11, letterSpacing: 5, fontWeight: "bold" }}>ORACLE • ATHENA 08</span>
      <span style={{ color: "#fff1dc", fontSize: 42, fontWeight: "light", letterSpacing: 2, lineHeight: 1.1 }}>{time.timeHm}</span>
      <span style={{ color: "#56eaff", fontSize: 11, letterSpacing: 3 }}>{time.dateDisplay.toUpperCase()}  /  NEON ETERNAL</span>
    </div>
  </div>;
}
