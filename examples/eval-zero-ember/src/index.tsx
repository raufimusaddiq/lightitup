export default function EmberChronoforge() {
  const time = useSource("system.time") || {} as any;
  const cpu = useSource("system.cpu") || {} as any;
  const mem = useSource("system.memory") || {} as any;
  const accent = (useTheme() as any).accent || "#ff5a36";

  const sec = Number((time as any).second || 0);
  const spin = sec * 6;
  const cpuPct = Math.round(cpu.usage || 18);
  const memPct = Math.round(mem.usagePercent || 42);
  const bloomStr = 0.32 + cpuPct / 170;

  return (
    <div
      style={{
        width: 400,
        height: 640,
        display: "flex",
        flexDirection: "column",
        alignItems: "center",
        justifyContent: "space-between",
        padding: 18,
        borderRadius: 28,
        background: "rgba(10,10,12,0.92)",
        borderWidth: 1,
        borderColor: "rgba(255,255,255,0.10)",
      }}
    >
      <div
        style={{
          display: "flex",
          flexDirection: "row",
          justifyContent: "space-between",
          width: "100%",
          alignItems: "center",
        }}
      >
        <span style={{ fontSize: 9, fontWeight: "semibold", letterSpacing: 2.2, color: "rgba(246,245,241,0.40)" }}>
          CHRONOFORGE Mk.II
        </span>
        <span style={{ fontSize: 9, fontWeight: "bold", letterSpacing: 1.4, color: accent as any }}>WGPU · FORGED</span>
      </div>

      <canvas3d
        width={360}
        height={360}
        style={{ borderRadius: 22, background: "radial-gradient(60% 60% at 50% 40%, rgba(255,90,54,0.14), rgba(0,0,0,0))" }}
        draw={(ctx: any) => {
          ctx.clear(null);
          ctx.exposure(1.15);
          ctx.toneMapping("aces");
          ctx.bloom({ threshold: 0.9, strength: bloomStr, radius: 0.45 });
          ctx.camera([0, 0.6, 4.2], [0, 0.15, 0], { fov: 34 });
          ctx.ambient("#8aa8ff", 0.28);
          ctx.light([3.5, 4.5, 3.0], { kind: "directional", color: "#ffffff", intensity: 1.8 });
          ctx.light([-2.5, 2.0, -2.0], { kind: "directional", color: "#7aa2f7", intensity: 0.9 });
          ctx.light([0, -1.2, 1.8], { kind: "point", color: accent, intensity: 3.2, distance: 5 });

          const s = spin;
          const cpuS = cpuPct / 100;

          ctx.box({ position: [0, -1.2, 0], scale: [1.15, 0.18, 1.15], color: "#121214", roughness: 0.85, metalness: 0.15 });

          ctx.group({ position: [0, 0.15, 0], rotationDeg: [0, s * 0.08, 0] }, () => {
            ctx.box({ scale: [0.42, 1.8, 0.42], color: "#15151a", roughness: 0.78, metalness: 0.22 });
            ctx.plane({
              position: [0, 0, 0.215],
              scale: [0.08, 1.1, 1],
              color: accent,
              emissive: accent,
              emissiveIntensity: 1.2 + cpuS * 1.8,
            });
            ctx.plane({
              position: [0.215, 0, 0],
              rotationDeg: [0, 90, 0],
              scale: [0.04, 1.0, 1],
              color: "#ff7a45",
              emissive: "#ff5a36",
              emissiveIntensity: 0.6 + cpuS,
            });
            ctx.plane({
              position: [-0.215, 0, 0],
              rotationDeg: [0, -90, 0],
              scale: [0.04, 1.0, 1],
              color: "#ff7a45",
              emissive: "#ff5a36",
              emissiveIntensity: 0.6 + cpuS,
            });
          });

          ctx.torus({
            rotationDeg: [75, s * 0.9, 0],
            scale: [1.25, 1.25, 1.25],
            radius: 0.42,
            tube: 0.025,
            color: "#2a2a30",
            roughness: 0.35,
            metalness: 0.9,
            segments: 64,
          });
          ctx.torus({
            rotationDeg: [15, -s * 0.6, 35],
            scale: [1.05, 1.05, 1.05],
            radius: 0.38,
            tube: 0.018,
            color: accent,
            emissive: accent,
            emissiveIntensity: 0.8 + cpuS * 0.6,
            roughness: 0.4,
            metalness: 0.7,
            segments: 48,
          });
          ctx.torus({
            rotationDeg: [90, s * 0.4, 90],
            scale: 0.82,
            radius: 0.32,
            tube: 0.012,
            color: "#7aa2f7",
            roughness: 0.2,
            metalness: 0.95,
            segments: 32,
          });

          ctx.group({ position: [0, 0.35, 0.05], rotationDeg: [s * 0.3, s * 0.5, s * 0.2] }, () => {
            ctx.octahedron({
              scale: 0.26,
              color: "#f6f5f1",
              emissive: accent,
              emissiveIntensity: 0.15 + cpuS * 0.5,
              roughness: 0.18,
              metalness: 0.75,
            });
            ctx.icosphere({
              scale: 0.36,
              color: "#7aa2f7",
              roughness: 0.15,
              metalness: 0.92,
              wireframe: true,
              segments: 2,
              opacity: 0.55,
            });
          });

          const embers = [];
          for (let i = 0; i < 14; i++) {
            const a = (i / 14) * Math.PI * 2 + s * 0.015;
            const r = 0.65 + Math.sin(i * 1.3) * 0.12;
            const y = 0.15 + Math.sin(a * 2.1 + i) * 0.55 + (i % 3) * 0.18;
            const sz = 0.018 + cpuS * 0.02 + Math.abs(Math.sin(i * 0.7)) * 0.012;
            embers.push({ position: [Math.cos(a) * r, y, Math.sin(a) * r], scale: sz });
          }
          ctx.instances("sphere", embers, {
            color: "#ff9a5a",
            emissive: "#ff5a36",
            emissiveIntensity: 2.2 + cpuS * 1.5,
            roughness: 0.9,
            metalness: 0,
          });

          ctx.cone({
            position: [0, 1.25, 0],
            scale: 0.16,
            color: "#e8e6ff",
            roughness: 0.1,
            metalness: 0.2,
            emissive: "#7aa2f7",
            emissiveIntensity: 0.35,
          });
        }}
      />

      <div style={{ display: "flex", flexDirection: "column", alignItems: "center", gap: 4, width: "100%" }}>
        <span
          style={{
            fontSize: 34,
            fontWeight: "bold",
            color: "#f6f5f1",
            fontVariant: "tabular-nums",
            letterSpacing: -0.8,
            textShadow: "0 1px 12px rgba(0,0,0,0.85)",
          }}
        >
          {(time as any).timeHm || "14:42"}
        </span>
        <span style={{ fontSize: 11, color: "rgba(246,245,241,0.48)", letterSpacing: 1.2 }}>
          {((time as any).weekdayShort || "SAT") + " · " + ((time as any).dateDisplay || "28 Nov")}
        </span>
      </div>

      <div style={{ display: "flex", flexDirection: "row", width: "100%", gap: 8 }}>
        <div
          style={{
            display: "flex",
            flexDirection: "column",
            flexGrow: 1,
            padding: 10,
            borderRadius: 14,
            background: "rgba(255,255,255,0.05)",
            borderWidth: 1,
            borderColor: "rgba(255,255,255,0.06)",
          }}
        >
          <span style={{ fontSize: 8, letterSpacing: 1.2, color: "rgba(246,245,241,0.38)" }}>CPU LOAD</span>
          <span style={{ fontSize: 16, fontWeight: "semibold", color: "#f6f5f1", fontVariant: "tabular-nums" }}>{cpuPct + "%"}</span>
        </div>
        <div
          style={{
            display: "flex",
            flexDirection: "column",
            flexGrow: 1,
            padding: 10,
            borderRadius: 14,
            background: "rgba(255,255,255,0.05)",
            borderWidth: 1,
            borderColor: "rgba(255,255,255,0.06)",
          }}
        >
          <span style={{ fontSize: 8, letterSpacing: 1.2, color: "rgba(246,245,241,0.38)" }}>MEMORY</span>
          <span style={{ fontSize: 16, fontWeight: "semibold", color: "#f6f5f1", fontVariant: "tabular-nums" }}>{memPct + "%"}</span>
        </div>
        <div
          style={{
            display: "flex",
            flexDirection: "column",
            alignItems: "center",
            justifyContent: "center",
            padding: 10,
            borderRadius: 14,
            background: "rgba(122,162,247,0.12)",
            borderWidth: 1,
            borderColor: "rgba(122,162,247,0.18)",
          }}
        >
          <span style={{ fontSize: 8, letterSpacing: 1.2, color: "rgba(122,162,247,0.8)" }}>SEC</span>
          <span style={{ fontSize: 18, fontWeight: "bold", color: "#7aa2f7", fontVariant: "tabular-nums" }}>{(time as any).second || "00"}</span>
        </div>
      </div>
    </div>
  );
}
