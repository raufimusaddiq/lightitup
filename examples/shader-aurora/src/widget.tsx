const AURORA_WGSL = `
let uv = in.uv;
let t = u.resolution_time.z;
let cpu_norm = clamp(u.params0.x / 100.0, 0.08, 1.0);
let wave1 = sin(uv.x * 6.2831 + t * 0.9 + fft_band(1u) * 3.0) * 0.16;
let wave2 = cos(uv.x * 11.0 - t * 1.2 + fft_band(5u) * 4.0) * 0.11;
let band = smoothstep(0.42, 0.0, abs(uv.y - 0.56 - wave1 - wave2));
let base = vec3<f32>(0.06, 0.07, 0.11);
let teal = vec3<f32>(0.18, 0.84, 0.72);
let coral = vec3<f32>(1.0, 0.35, 0.21);
let glow = mix(teal, coral, clamp(uv.x * 0.75 + cpu_norm * 0.45, 0.0, 1.0));
let col = base + glow * (band * (0.65 + cpu_norm * 0.55) + 0.14 * (1.0 - uv.y));
return vec4<f32>(col, 0.92);
`;

export default function ShaderAurora() {
  const time = useSource("system.time") || {};
  const cpu = useSource("system.cpu") || {};
  const fft = useSource("audio.fft") || {};

  const cpuPct = Math.round(cpu.usage || 0);
  const sec = Number(time.second || 0);
  const bands = Array.isArray(fft.bands) && fft.bands.length === 16
    ? fft.bands
    : [0.22, 0.45, 0.68, 0.52, 0.41, 0.62, 0.48, 0.35, 0.28, 0.24, 0.2, 0.18, 0.15, 0.12, 0.1, 0.08];

  return (
    <div
      key="aurora-root"
      style={{
        width: 360,
        height: 148,
        position: "relative",
        borderRadius: 16,
        borderWidth: 1,
        borderColor: "rgba(255, 255, 255, 0.16)",
        padding: 16,
        display: "flex",
        flexDirection: "column",
        justifyContent: "space-between",
      }}
    >
      <shader
        width={358}
        height={146}
        time={sec + 4.2}
        uniforms={[cpuPct]}
        audioBands={bands}
        wgsl={AURORA_WGSL}
        style={{
          position: "absolute",
          top: 0,
          left: 0,
          borderRadius: 15,
        }}
      />

      <div style={{ display: "flex", flexDirection: "row", justifyContent: "space-between", alignItems: "center" }}>
        <span style={{ fontSize: 10, fontWeight: "bold", letterSpacing: 1.4, color: "#f6f5f1" }}>
          AURORA WGSL · SHADER
        </span>
        <span style={{ fontSize: 11, fontWeight: "semibold", color: "#ff5a36", fontVariant: "tabular-nums" }}>
          {time.timeHm || "00:00"}
        </span>
      </div>

      <div style={{ display: "flex", flexDirection: "row", justifyContent: "space-between", alignItems: "flex-end" }}>
        <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>
          <span style={{ fontSize: 22, fontWeight: "semibold", color: "#ffffff", fontVariant: "tabular-nums" }}>
            {`${cpuPct}% CPU`}
          </span>
          <span style={{ fontSize: 11, color: "rgba(246,245,241,0.72)" }}>
            wgpu DX12 fragment + DirectWrite HUD
          </span>
        </div>
        <span style={{ fontSize: 11, color: "rgba(246,245,241,0.82)", fontVariant: "tabular-nums" }}>
          {`${Math.round((bands[1] || 0) * 100)}% bass`}
        </span>
      </div>
    </div>
  );
}
