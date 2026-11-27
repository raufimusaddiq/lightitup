export default function Orbital3D() {
  const time = useSource("system.time") || {};
  const cpu = useSource("system.cpu") || {};
  const gpu = useSource("system.gpu") || {};
  const theme = useTheme();
  const [orbit, setOrbit] = useState({ yaw: 32, pitch: 24 });

  const accent = theme.accent || "#ff5a36";
  const cpuPct = Math.round(cpu.usage || 0);
  const vramUsed = Math.round(gpu.vramUsedMb || 0);
  const vramBudget = Math.round(gpu.vramBudgetMb || 0);
  const gpuName = String(gpu.name || "DX12 Adapter").slice(0, 26);
  const sec = Number(time.second || 0);
  const spin = sec * 6 + orbit.yaw;

  return (
    <div
      key="orbital-shell"
      style={{
        width: 380,
        height: 220,
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        justifyContent: "space-between",
        padding: 16,
        gap: 14,
        borderRadius: 18,
        background: "rgba(20, 20, 19, 0.72)",
        borderWidth: 1,
        borderColor: "rgba(255, 255, 255, 0.14)",
      }}
    >
      <canvas3d
        key="orbital-stage"
        width={186}
        height={186}
        onDrag={(ev) => {
          const r = typeof ev.ratio === "number" ? ev.ratio : 0.5;
          setOrbit({ yaw: Math.round(r * 180), pitch: Math.round((r - 0.5) * 60 + 24) });
        }}
        style={{
          borderRadius: 14,
          background: "rgba(255, 255, 255, 0.03)",
          borderWidth: 1,
          borderColor: "rgba(255, 255, 255, 0.08)",
        }}
        draw={(ctx) => {
          ctx.clear(null);
          // Metals reflect their surroundings: a soft studio gradient (lighting only, not drawn).
          ctx.environment({
            wgsl: "fn sky(d: vec3f) -> vec3f { return mix(vec3f(0.02, 0.025, 0.04), vec3f(0.55, 0.6, 0.7), smoothstep(-0.3, 0.9, d.y)); }",
            intensity: 1.2,
          });
          ctx.ambient("#89b4fa", 0.6);
          ctx.camera([0, 1.35, 3.65], [0, 0, 0], { fov: 40 });
          ctx.light("directional", { position: [4.5, 5.5, 4.0], color: "#ffffff", intensity: 3 });
          ctx.light("point", { position: [-3.5, -2.0, 2.5], color: accent, intensity: 18 });

          ctx.torus({
            color: accent,
            rotationDeg: [orbit.pitch + 35, spin, 14],
            scale: 1.8,
            metalness: 0.85,
            roughness: 0.22,
            segments: 96,
          });
          ctx.torus({
            color: "#7aa2f7",
            rotationDeg: [-orbit.pitch - 20, -spin * 0.7, 52],
            scale: 1.4,
            metalness: 0.78,
            roughness: 0.26,
            wireframe: true,
            segments: 40,
          });
          ctx.octahedron({
            color: "#f6f5f1",
            emissive: accent,
            emissiveIntensity: 0.6,
            rotationDeg: [spin * 0.5, orbit.yaw, 20],
            scale: 0.6,
            metalness: 0.45,
            roughness: 0.2,
          });
          const satAngle = (spin * Math.PI) / 180;
          ctx.sphere({
            color: "#7ee787",
            emissive: "#2ea043",
            position: [Math.cos(satAngle) * 1.25, Math.sin(satAngle * 1.5) * 0.38, Math.sin(satAngle) * 1.25],
            scale: 0.28,
            metalness: 0.3,
            roughness: 0.3,
          });
        }}
      />

      <div style={{ display: "flex", flexDirection: "column", justifyContent: "space-between", height: 186, flexGrow: 1 }}>
        <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
          <span style={{ fontSize: 10, fontWeight: "semibold", letterSpacing: 1.4, color: accent }}>
            WGPU DX12 · ORBITAL 3D
          </span>
          <span style={{ fontSize: 22, fontWeight: "semibold", color: "#f6f5f1", fontVariant: "tabular-nums" }}>
            {time.timeHms || "00:00:00"}
          </span>
          <span style={{ fontSize: 11, color: "rgba(246,245,241,0.58)", maxLines: 1 }}>
            {gpuName}
          </span>
        </div>

        <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
          <div style={{ display: "flex", flexDirection: "row", justifyContent: "space-between", alignItems: "center" }}>
            <span style={{ fontSize: 11, color: "rgba(246,245,241,0.62)" }}>CPU LOAD</span>
            <span style={{ fontSize: 14, fontWeight: "semibold", color: "#f6f5f1", fontVariant: "tabular-nums" }}>
              {`${cpuPct}%`}
            </span>
          </div>
          <div style={{ display: "flex", flexDirection: "row", justifyContent: "space-between", alignItems: "center" }}>
            <span style={{ fontSize: 11, color: "rgba(246,245,241,0.62)" }}>VRAM</span>
            <span style={{ fontSize: 12, fontWeight: "medium", color: "#7aa2f7", fontVariant: "tabular-nums" }}>
              {`${vramUsed} / ${vramBudget} MB`}
            </span>
          </div>
          <div style={{ display: "flex", flexDirection: "row", justifyContent: "space-between", alignItems: "center" }}>
            <span style={{ fontSize: 11, color: "rgba(246,245,241,0.62)" }}>ORBIT</span>
            <span style={{ fontSize: 11, color: "rgba(246,245,241,0.78)", fontVariant: "tabular-nums" }}>
              {`${orbit.yaw}° / ${orbit.pitch}°`}
            </span>
          </div>
        </div>
      </div>
    </div>
  );
}
