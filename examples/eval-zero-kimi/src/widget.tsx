const TAU = Math.PI * 2;

const sky = /* wgsl */ `
fn sky(dir: vec3f) -> vec3f {
  let horizon = pow(1.0 - abs(dir.y), 4.0);
  let key = pow(max(dot(dir, normalize(vec3f(-0.5, 0.7, 0.4))), 0.0), 28.0);
  return vec3f(0.018, 0.026, 0.05)
    + vec3f(0.10, 0.18, 0.30) * horizon
    + vec3f(2.4, 1.65, 0.9) * key;
}
`;

export default function Solstice() {
  const time = useSource("system.time");
  const hour = Number(time?.hour ?? 0);
  const minute = Number(time?.minute ?? 0);
  const second = Number(time?.second ?? 0);
  const orbit = (second / 60) * TAU;
  const slowOrbit = ((minute * 60 + second) / 3600) * TAU;
  const hourProgress = ((hour % 12) * 3600 + minute * 60 + second) / 43200;

  const ticks = Array.from({ length: 60 }, (_, i) => {
    const a = (i / 60) * TAU;
    const major = i % 5 === 0;
    return {
      position: [Math.cos(a) * 1.19, Math.sin(a) * 1.19, 0] as [number, number, number],
      rotation: [0, 0, a] as [number, number, number],
      scale: [major ? 0.055 : 0.025, major ? 0.012 : 0.006, 0.008] as [number, number, number],
      color: major ? "#f3cf8b" : "#486473",
    };
  });

  const stars = Array.from({ length: 42 }, (_, i) => {
    const a = i * 2.399963;
    const r = 1.35 + ((i * 37) % 100) / 150;
    const size = 0.008 + (i % 4) * 0.003;
    return {
      position: [Math.cos(a) * r, Math.sin(a) * r * 0.74, -0.8 - (i % 5) * 0.16] as [number, number, number],
      scale: size,
      color: i % 7 === 0 ? "#f3cf8b" : "#8db9cc",
    };
  });

  return (
    <div style={{
      width: 360,
      height: 420,
      position: "relative",
      overflow: "visible",
      color: "#edf5f6",
      fontFamily: "Segoe UI",
    }}>
      <div style={{
        position: "absolute",
        top: 22,
        left: 26,
        right: 26,
        display: "flex",
        alignItems: "center",
        justifyContent: "space-between",
        textShadow: "0 1px 4px rgba(0,0,0,0.9)",
      }}>
        <div style={{ display: "flex", flexDirection: "column" }}>
          <div style={{ fontSize: 12, fontWeight: 600, letterSpacing: 4.2 }}>SOLSTICE</div>
          <div style={{ fontSize: 7, letterSpacing: 2.1, color: "#91a6ad", marginTop: 5 }}>
            ORBITAL TIMEPIECE
          </div>
        </div>
        <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
          <div style={{
            width: 5,
            height: 5,
            borderRadius: 5,
            background: "#e7c77e",
            boxShadow: "0 0 8px rgba(231,199,126,0.8)",
          }} />
          <span style={{ fontSize: 8, letterSpacing: 1.8, color: "#c4d1d3" }}>LIVE</span>
        </div>
      </div>

      <canvas3d width={360} height={310} style={{ position: "absolute", top: 53, left: 0 }} draw={(ctx) => {
        ctx.camera([0, 0.55, 5.1], [0, 0, 0], { fov: 35 });
        ctx.clear(null);
        ctx.toneMapping("neutral");
        ctx.exposure(0.95);
        ctx.environment({ wgsl: sky, intensity: 0.85, rotationDeg: 25 });
        ctx.ambient("#8ba4bb", 0.24);
        ctx.light("directional", {
          position: [-3, 4, 5],
          color: "#ffe0a3",
          intensity: 3.2,
        });
        ctx.light("point", {
          position: [2.6, 0.2, 2.2],
          color: "#65c8e8",
          intensity: 13,
          distance: 8,
        });
        ctx.light("point", {
          position: [-2, -1.6, 1],
          color: "#e5a752",
          intensity: 7,
          distance: 7,
        });
        ctx.bloom({ threshold: 1.15, strength: 0.22, radius: 0.45 });

        ctx.instances("icosphere", stars, {
          emissive: "#a8d7e5",
          emissiveIntensity: 1.7,
          roughness: 1,
        });

        ctx.group({ rotation: [0.08, slowOrbit * 0.08, -0.15] }, () => {
          ctx.sphere({
            key: "planet",
            radius: 0.79,
            segments: 64,
            color: "#142c3a",
            metalness: 0.52,
            roughness: 0.3,
            emissive: "#07151f",
            emissiveIntensity: 0.7,
          });
          ctx.sphere({
            radius: 0.803,
            segments: 24,
            color: "#70b4c5",
            emissive: "#244b5a",
            emissiveIntensity: 0.35,
            wireframe: true,
            transparent: true,
            opacity: 0.14,
            roughness: 0.8,
          });
        });

        ctx.group({ rotation: [1.06, 0.14, -0.34] }, () => {
          ctx.torus({
            radius: 1.19,
            tube: 0.012,
            segments: 128,
            color: "#c8a45e",
            metalness: 0.9,
            roughness: 0.22,
            emissive: "#5c421d",
            emissiveIntensity: 0.25,
          });
          ctx.instances("box", ticks, {
            metalness: 0.65,
            roughness: 0.32,
            emissive: "#7b5c2c",
            emissiveIntensity: 0.35,
          });
          ctx.group({ rotation: [0, 0, orbit] }, () => {
            ctx.sphere({
              position: [1.19, 0, 0],
              radius: 0.09,
              segments: 32,
              color: "#f4d79b",
              metalness: 0.45,
              roughness: 0.24,
              emissive: "#d9a84f",
              emissiveIntensity: 0.8,
            });
          });
        });

        ctx.group({ rotation: [0.56, -0.5, 0.58] }, () => {
          ctx.torus({
            radius: 0.98,
            tube: 0.008,
            segments: 128,
            color: "#7fb9c9",
            metalness: 0.82,
            roughness: 0.26,
            emissive: "#285c6b",
            emissiveIntensity: 0.5,
          });
          ctx.group({ rotation: [0, 0, -slowOrbit] }, () => {
            ctx.sphere({
              position: [0.98, 0, 0],
              radius: 0.055,
              segments: 24,
              color: "#a9e4ec",
              roughness: 0.3,
              emissive: "#6bc8d9",
              emissiveIntensity: 1.1,
            });
          });
        });
      }} />

      <div style={{
        position: "absolute",
        left: 26,
        right: 26,
        bottom: 28,
        display: "flex",
        flexDirection: "column",
        textShadow: "0 2px 5px rgba(0,0,0,0.92)",
      }}>
        <div style={{ display: "flex", alignItems: "flex-end", justifyContent: "space-between", width: "100%" }}>
          <div style={{ display: "flex", alignItems: "flex-end", gap: 9, flexShrink: 0 }}>
            <span style={{
              fontSize: 48,
              fontWeight: 300,
              letterSpacing: -2.2,
              lineHeight: 0.95,
              fontVariant: "tabular-nums",
            }}>{time?.timeHm ?? "--:--"}</span>
            <span style={{
              fontSize: 16,
              fontWeight: 300,
              color: "#d4b873",
              fontVariant: "tabular-nums",
              marginBottom: 4,
            }}>{time?.second ?? "--"}</span>
          </div>
          <div style={{ display: "flex", flexDirection: "column", alignItems: "flex-end", textAlign: "right", marginBottom: 4, marginLeft: 18, minWidth: 84 }}>
            <div style={{ fontSize: 9, fontWeight: 600, letterSpacing: 1.5 }}>
              {(time?.weekday ?? "--------").toUpperCase()}
            </div>
            <div style={{ fontSize: 10, color: "#a8b8bc", letterSpacing: 0.8, marginTop: 6 }}>
              {(time?.dateDisplay ?? "").split(/[•·]/).pop()?.trim()}
            </div>
          </div>
        </div>
        <div style={{ height: 2, minHeight: 2, background: "rgba(145,174,183,0.3)", marginTop: 15, overflow: "hidden" }}>
          <div style={{
            width: `${Math.max(1.5, hourProgress * 100)}%`,
            height: 2,
            minHeight: 2,
            background: "linear-gradient(90deg, #5e8e9d, #e4c37d)",
            boxShadow: "0 0 5px rgba(228,195,125,0.45)",
          }} />
        </div>
      </div>
    </div>
  );
}
