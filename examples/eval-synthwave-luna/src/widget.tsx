const NEON = "#ff3cac";
const CYAN = "#26f7ff";

export default function LunaSynthwave() {
  const time = useSource("system.time");
  const cpu = useSource("system.cpu");
  const memory = useSource("system.memory");
  const audio = useSource("audio.fft");
  const unix = Number(time.unixMs || Date.now());
  const t = unix / 1000;
  const bands = audio.bands || [];
  const pulse = Math.min(1, Math.max(0, Number(audio.peak || 0)));

  return <div style={{ width: 420, height: 420, position: "relative", display: "flex", flexDirection: "column", overflow: "hidden" }}>
    <canvas3d width={420} height={420} draw={(ctx) => {
      ctx.clear(null);
      ctx.camera([0, 0.45, 5.6], [0, 0.05, 0], { fov:  thirtyFive });
      ctx.ambient("#5630a0", 0.72);
      ctx.light("directional", { position: [-3, 4, 4], target: [0, 0, 0], color: "#ffb0de", intensity: 3.2, castShadow: true });
      ctx.light("point", { position: [2.2, 0.8, 2.8], color: CYAN, intensity: 32, distance: 8, decay: 2 });
      ctx.light("point", { position: [-2, -0.7, 2.3], color: NEON, intensity: 28, distance: 7, decay: 2 });
      ctx.toneMapping("aces");
      ctx.exposure(1.08);
      ctx.bloom({ threshold: 0.85, strength: 0.8, radius: 0.65 });
      ctx.fog({ color: "#10052c", near: 3.5, far: 8 });

      ctx.group({ rotation: [0, Math.sin(t * 0.42) * 0.12, 0] }, () => {
        ctx.cylinder({ key: "pedestal", radius: 0.9, height: 0.34, position: [0, -1.48, 0], color: "#17102e", metalness: 0.82, roughness: 0.24, castShadow: true });
        ctx.torus({ position: [0, -1.27, 0], rotation: [Math.PI / 2, 0, 0], radius: 0.84, tube: 0.035, color: CYAN, emissive: CYAN, emissiveIntensity: 2.8 });
        ctx.cylinder({ radius: 0.63, height: 0.16, position: [0, -1.28, 0], color: "#34204f", metalness: 0.65, roughness: 0.25 });
        ctx.sphere({ key: "head", radius: 0.91, position: [0, -0.16, 0], scale: [0.78, 1.08, 0.78], color: "#b18aaa", metalness: 0.18, roughness: 0.38, castShadow: true });
        ctx.sphere({ radius: 0.34, position: [0, -0.03, 0.76], scale: [1.15, 0.82, 0.24], color: "#d19db9", roughness: 0.32 });
        ctx.sphere({ radius: 0.14, position: [-0.29, 0.15, 0.71], scale: [1.0, 0.42, 0.35], color: "#160d2d", emissive: NEON, emissiveIntensity: 2.2 });
        ctx.sphere({ radius: 0.14, position: [0.29, 0.15, 0.71], scale: [1.0, 0.42, 0.35], color: "#160d2d", emissive: CYAN, emissiveIntensity: 2.2 });
        ctx.box({ position: [0, -0.38, 0.73], scale: [0.48, 0.045, 0.045], color: "#4b1c68", emissive: NEON, emissiveIntensity: 1.6 });
        ctx.cone({ radius: 0.24, height: 0.85, position: [0, 0.92, 0], color: "#d5a5bd", roughness: 0.3, rotation: [0, 0, Math.PI] });
        ctx.torus({ position: [0, 0.08, -0.05], rotation: [Math.PI / 2, 0, 0], radius: 1.15, tube: 0.025, color: NEON, emissive: NEON, emissiveIntensity: 3.4 });
        ctx.torus({ position: [0, 0.08, -0.1], rotation: [Math.PI / 2, 0, 0], radius: 1.34, tube: 0.018, color: CYAN, emissive: CYAN, emissiveIntensity: 2.5 });
      });

      const rays = [];
      for (let i = 0; i < 18; i++) {
        const a = (i / 18) * Math.PI * 2 + t * 0.08;
        const r = 1.48 + (i % 3) * 0.035;
        rays.push({ position: [Math.cos(a) * r, 0.08 + Math.sin(a) * r, -0.25], rotation: [0, 0, -a], scale: [0.018, 0.22 + (i % 4) * 0.05, 0.018], color: i % 2 ? NEON : CYAN });
      }
      ctx.instances("box", rays, { emissive: NEON, emissiveIntensity: 2.2, metalness: 0.2, roughness: 0.3 });
    }} />
    <div style={{ position: "absolute", left: 22, top: 22, display: "flex", flexDirection: "column", gap: 3, color: "#f8d7ff", fontFamily: "monospace", textShadow: "0 1px 4px rgba(0,0,0,0.9)" }}>
      <span style={{ fontSize: 11, letterSpacing: 2, color: CYAN }}>LUNA / ORACLE-80</span>
      <span style={{ fontSize: 27, fontWeight: "bold", color: "#ffffff" }}>{time.timeHm}</span>
      <span style={{ fontSize: 10, color: "#ff9ddd" }}>{time.weekdayShort} · {time.dateDisplay}</span>
    </div>
    <div style={{ position: "absolute", right: 22, top: 25, display: "flex", flexDirection: "column", alignItems: "flex-end", gap: 3, color: "#d6fbff", fontFamily: "monospace", textShadow: "0 1px 4px rgba(0,0,0,0.9)" }}>
      <span style={{ fontSize: 10, color: NEON }}>SYSTEM SIGILS</span>
      <span style={{ fontSize: 11 }}>CPU {Math.round(cpu.usage || 0)}%</span>
      <span style={{ fontSize: 11 }}>RAM {Math.round(memory.usagePercent || 0)}%</span>
    </div>
    <span style={{ position: "absolute", bottom: 16, left: 0, right: 0, textAlign: "center", fontSize: 9, letterSpacing: 3, color: "#ffc2ea", fontFamily: "monospace", textShadow: "0 1px 4px rgba(0,0,0,0.9)" }}>NEON DELPHI // AUDIO {Math.round(pulse * 100)}%</span>
  </div>;
}

const thirtyFive = 35;
