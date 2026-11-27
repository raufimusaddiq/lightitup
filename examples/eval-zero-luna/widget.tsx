import { useSource } from "lightitup";

const cpu = useSource("system.cpu");
const memory = useSource("system.memory");
const time = useSource("system.time");

const clamp = (n: number) => Math.max(0, Math.min(100, n));
const pct = (n: number) => `${Math.round(n)}%`;

export default function Widget() {
  const cpuLevel = clamp(cpu.usage);
  const memLevel = clamp(memory.usagePercent);

  return (
    <div style={{ width: 520, height: 620, position: "relative" }}>
      <canvas3d style={{ width: "100%", height: "100%" }}>
        {(ctx) => {
          ctx.camera([0, 0.05, 7], [0, 0, 0], { fov: 34 });
          ctx.clear(null);
          ctx.ambient("#17243c", 0.42);
          ctx.light("hemisphere", { color: "#b7d9ff", groundColor: "#07101e", intensity: 1.6 });
          ctx.light("point", { position: [2.5, 2.7, 4], color: "#61d8ff", intensity: 35, distance: 12, decay: 2 });
          ctx.light("point", { position: [-3, -1.5, 2], color: "#7a5cff", intensity: 22, distance: 10, decay: 2 });
          ctx.bloom({ threshold: 0.8, strength: 0.7, radius: 0.65 });
          ctx.toneMapping("agx");

          ctx.mesh("icosphere", { key: "core", scale: 1.12, color: "#1d2949", metalness: 0.62, roughness: 0.2, emissive: "#1462b7", emissiveIntensity: 0.9, segments: 3 });
          ctx.mesh("sphere", { scale: 0.78, color: "#3ce5ff", metalness: 0.1, roughness: 0.18, emissive: "#12bce8", emissiveIntensity: 2.8 });
          ctx.mesh("torus", { key: "ringA", rotationDeg: [63, 0, 18], scale: 1.48, tube: 0.035, color: "#70efff", emissive: "#20dfff", emissiveIntensity: 4.5, metalness: 0.2, roughness: 0.25 });
          ctx.mesh("torus", { key: "ringB", rotationDeg: [0, 68, -28], scale: 1.75, tube: 0.025, color: "#a98cff", emissive: "#7659ff", emissiveIntensity: 3.2, metalness: 0.2, roughness: 0.25 });
          ctx.mesh("torus", { rotationDeg: [86, 12, 0], scale: 1.25, tube: 0.014, color: "#d5f8ff", emissive: "#7befff", emissiveIntensity: 4.2 });
          ctx.instances("octahedron", Array.from({ length: 10 }, (_, i) => ({ position: [Math.cos(i * 0.63) * 1.55, Math.sin(i * 0.93) * 1.2, -0.3 + (i % 3) * 0.25], scale: 0.045 + (i % 2) * 0.025, rotationDeg: [i * 19, i * 31, i * 11], color: i % 2 ? "#8e76ff" : "#59efff" })), { emissive: "#48dcff", emissiveIntensity: 3 });
        }}
      </canvas3d>

      <div style={{ position: "absolute", left: 30, top: 34, color: "#d8f7ff", fontFamily: "Segoe UI", letterSpacing: 2, fontSize: 13, textShadow: "0 1px 4px rgba(0,0,0,0.9)" }}>
        L I G H T / C O R E
      </div>
      <div style={{ position: "absolute", right: 30, top: 32, textAlign: "right", color: "#8fa9c9", fontFamily: "Segoe UI", fontSize: 12, textShadow: "0 1px 4px rgba(0,0,0,0.9)" }}>
        <div>{time.timeHm}</div><div style={{ color: "#587493", fontSize: 10, marginTop: 4 }}>{time.weekdayShort.toUpperCase()}</div>
      </div>
      <div style={{ position: "absolute", left: 28, right: 28, bottom: 28, display: "flex", gap: 12, fontFamily: "Segoe UI", color: "#d8f7ff", textShadow: "0 1px 4px rgba(0,0,0,0.9)" }}>
        <div style={{ flexGrow: 1, padding: 12, background: "rgba(7,18,37,0.64)", borderWidth: 1, borderColor: "rgba(94,214,255,0.35)", borderRadius: 12 }}>
          <div style={{ color: "#75dfff", fontSize: 10, letterSpacing: 1 }}>PROCESSOR</div><div style={{ fontSize: 24, fontWeight: "bold", marginTop: 4 }}>{pct(cpuLevel)}</div>
        </div>
        <div style={{ flexGrow: 1, padding: 12, background: "rgba(14,11,42,0.64)", borderWidth: 1, borderColor: "rgba(166,125,255,0.35)", borderRadius: 12 }}>
          <div style={{ color: "#b59cff", fontSize: 10, letterSpacing: 1 }}>MEMORY</div><div style={{ fontSize: 24, fontWeight: "bold", marginTop: 4 }}>{pct(memLevel)}</div>
        </div>
      </div>
    </div>
  );
}
