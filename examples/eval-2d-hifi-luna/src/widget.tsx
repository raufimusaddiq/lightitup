export default function HiFiClock() {
  const time = useSource("system.time");
  const audio = useSource("audio.volume");
  const now = time.timeHm || "--:--";
  const level = Math.max(0, Math.min(100, Number(audio.volume || 0)));
  return <div style={{ width: 520, height: 310, display: "flex", flexDirection: "column", background: "#211912", borderRadius: 14, padding: 12, boxShadow: "0 8px 28px rgba(0,0,0,0.48)" }}>
    <div style={{ width: 496, height: 286, display: "flex", flexDirection: "column", background: "linear-gradient(145deg, #dfc99d, #a9824d)", borderRadius: 10, padding: 2 }}>
      <div style={{ width: 492, height: 282, display: "flex", flexDirection: "column", background: "linear-gradient(180deg, #33251b, #241a14)", borderRadius: 8, padding: 15 }}>
        <div style={{ display: "flex", flexDirection: "row", justifyContent: "space-between", alignItems: "center", height: 26 }}>
          <span style={{ color: "#e6d0a5", fontSize: 12, fontWeight: "bold", letterSpacing: 3 }}>AKARI  •  STEREO AMPLIFIER</span>
          <span style={{ color: "#b89968", fontSize: 9, letterSpacing: 2 }}>MODEL  7200</span>
        </div>
        <div style={{ display: "flex", flexDirection: "row", gap: 12, height: 157, marginTop: 8 }}>
          <canvas width={208} height={157} draw={(ctx) => {
            ctx.roundRect(0, 0, 208, 157, 6, { fill: "#17120e", stroke: "#755b3c", strokeWidth: 1 });
            ctx.roundRect(7, 7, 194, 143, 4, { fill: "#322317" });
            ctx.arc(104, 142, 116, Math.PI * 1.16, Math.PI * 1.84, { stroke: "#c99d52", width: 1 });
            for (let i = 0; i <= 20; i++) {
              const a = Math.PI * 1.16 + (Math.PI * 0.68 * i / 20);
              const r1 = i % 2 === 0 ? 104 : 108, r2 = 115;
              const x1 = 104 + Math.cos(a) * r1, y1 = 142 + Math.sin(a) * r1;
              const x2 = 104 + Math.cos(a) * r2, y2 = 142 + Math.sin(a) * r2;
              ctx.line(x1, y1, x2, y2, { stroke: i > 16 ? "#e17b3d" : "#d8bb83", width: i % 2 === 0 ? 1.4 : 0.7 });
            }
            ["-20", "-10", "0", "+3", "+6"].forEach((n, i) => {
              const a = Math.PI * 1.16 + Math.PI * 0.68 * i / 4;
              ctx.text(104 + Math.cos(a) * 87 - 9, 142 + Math.sin(a) * 87 - 4, n, { color: "#d7bd8a", size: 8 });
            });
            ctx.text(87, 42, "VU", { color: "#e8cf9c", size: 17 });
            ctx.text(87, 62, "dB  •  L", { color: "#b99a69", size: 7 });
            const a = Math.PI * 1.16 + Math.PI * 0.68 * (level / 100);
            ctx.line(104, 142, 104 + Math.cos(a) * 91, 142 + Math.sin(a) * 91, { stroke: "#f0a24e", width: 2 });
            ctx.circle(104, 142, 4, { fill: "#d6b66f", stroke: "#7b582c", strokeWidth: 1 });
            ctx.text(11, 12, "L", { color: "#d0b77f", size: 7 });
          }} />
          <div style={{ flexGrow: 1, display: "flex", flexDirection: "column", alignItems: "center", justifyContent: "center", background: "linear-gradient(180deg, #211811, #17120e)", borderRadius: 6, borderWidth: 1, borderColor: "#765c3e" }}>
            <span style={{ color: "#e7a64e", fontFamily: "Consolas", fontSize: 45, fontWeight: "light", letterSpacing: 2, textShadow: "0 0 12px rgba(255,160,55,0.45)" }}>{now}</span>
            <span style={{ color: "#b49361", fontSize: 9, letterSpacing: 3, marginTop: 5 }}>{time.dateDisplay || "ANALOG • LOCAL TIME"}</span>
            <div style={{ width: 124, height: 1, background: "#715637", marginTop: 15 }} />
            <span style={{ color: "#d9c18d", fontSize: 10, letterSpacing: 2, marginTop: 9 }}>PHONO  ·  AUX  ·  TUNER</span>
          </div>
        </div>
        <div style={{ display: "flex", flexDirection: "row", alignItems: "center", justifyContent: "space-between", height: 47, marginTop: 10 }}>
          <div style={{ display: "flex", flexDirection: "column" }}>
            <span style={{ color: "#e1c895", fontSize: 9, letterSpacing: 2 }}>MASTER LEVEL</span>
            <span style={{ color: "#a98a5d", fontSize: 8, letterSpacing: 1, marginTop: 3 }}>{audio.muted ? "MUTED" : `OUTPUT  ${level}%`}</span>
          </div>
          <div style={{ display: "flex", flexDirection: "row", gap: 4, alignItems: "center" }}>
            {Array.from({ length: 18 }, (_, i) => <div key={i} style={{ width: 9, height: 6, borderRadius: 2, background: i < Math.round(level / 6) ? (i > 14 ? "#d46b37" : "#e2ad55") : "#59442e" }} />)}
          </div>
          <span style={{ color: "#d3b77e", fontSize: 9, letterSpacing: 2 }}>POWER  ●</span>
        </div>
      </div>
    </div>
  </div>;
}
