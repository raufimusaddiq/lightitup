const W = 720;
const H = 286;

function MaterialCanvas() {
  return <canvas width={W} height={H} style={{ position: "absolute", left: 0, top: 0 }} draw={(c) => {
    c.roundRect(0, 0, W, H, 17, { fill: "#26130d", stroke: "#120a06", strokeWidth: 2 });
    c.roundRect(2, 2, W - 4, H - 4, 15, { fill: "#4a2818", stroke: "#795039", strokeWidth: 1 });
    for (let y = 4; y < H - 4; y += 3) {
      const a = 0.035 + 0.025 * (0.5 + 0.5 * Math.sin(y * 1.73));
      for (let x = 4; x < W - 12; x += 24) {
        const bend = Math.sin(x * 0.027 + y * 0.11) * 1.2;
        c.line(x, y + bend, x + 22, y + Math.sin((x + 22) * 0.027 + y * 0.11) * 1.2, {
          stroke: `rgba(236,171,102,${a})`, width: 1,
        });
      }
    }
    c.roundRect(9, 9, W - 18, H - 18, 10, { fill: "#776145", stroke: "#1b0e08", strokeWidth: 2 });
    c.roundRect(11, 11, W - 22, H - 22, 9, { fill: "#c6b18a", stroke: "#ead9b6", strokeWidth: 1 });
    c.roundRect(13, 13, W - 26, H - 26, 8, { fill: "#b9a47e" });
    for (let y = 15; y < H - 16; y += 2) {
      const light = y % 6 === 1;
      c.line(17, y, W - 17, y, { stroke: light ? "rgba(255,244,216,0.09)" : "rgba(58,39,22,0.045)", width: 1 });
    }
    c.line(25, 55, W - 25, 55, { stroke: "rgba(66,43,23,0.42)", width: 1 });
    c.line(25, 56, W - 25, 56, { stroke: "rgba(255,241,205,0.42)", width: 1 });
    c.line(25, 200, W - 25, 200, { stroke: "rgba(66,43,23,0.38)", width: 1 });
    c.line(25, 201, W - 25, 201, { stroke: "rgba(255,241,205,0.38)", width: 1 });
    for (const [x, y] of [[22, 22], [698, 22], [22, 264], [698, 264]]) {
      c.circle(x, y, 5, { fill: "#6f5b3e", stroke: "#e0cda7", strokeWidth: 1 });
      c.circle(x - 1, y - 1, 2.8, { fill: "#a58e66" });
      c.line(x - 2.4, y + 1.8, x + 2.4, y - 1.8, { stroke: "#3d3021", width: 1 });
    }
    c.roundRect(404, 64, 286, 124, 7, { fill: "#4c3825", stroke: "#e2cda2", strokeWidth: 1 });
    c.roundRect(408, 68, 278, 116, 4, { fill: "#130d08", stroke: "#3d2a18", strokeWidth: 2 });
    c.radialGlow(548, 124, 145, 72, { inner: "rgba(174,78,10,0.18)", outer: "rgba(30,12,3,0)" });
    c.line(414, 73, 678, 73, { stroke: "rgba(255,225,173,0.13)", width: 1 });
  }} />;
}

function Meter({ x, channel, value }: { x: number; channel: string; value: number }) {
  const v = Math.max(0.025, Math.min(1, value));
  return <canvas width={176} height={122} style={{ position: "absolute", left: x, top: 65 }} draw={(c) => {
    const cx = 88;
    const cy = 105;
    const start = Math.PI * 1.12;
    const end = Math.PI * 1.88;
    c.roundRect(0, 0, 176, 122, 7, { fill: "#3f2c1b", stroke: "#ead3a6", strokeWidth: 1 });
    c.roundRect(4, 4, 168, 114, 4, { fill: "#1b1109", stroke: "#0d0905", strokeWidth: 2 });
    c.radialGlow(cx, 72, 91, 72, { inner: "rgba(222,119,24,0.32)", outer: "rgba(38,16,3,0.03)" });
    c.arc(cx, cy, 77, start, end, { stroke: "rgba(255,190,91,0.25)", width: 1 });
    for (let i = 0; i <= 24; i++) {
      const t = i / 24;
      const a = start + (end - start) * t;
      const major = i % 4 === 0;
      const hot = t > 0.79;
      const r1 = major ? 64 : 68;
      const r2 = 75;
      c.line(cx + Math.cos(a) * r1, cy + Math.sin(a) * r1, cx + Math.cos(a) * r2, cy + Math.sin(a) * r2, {
        stroke: hot ? (major ? "#ff7950" : "rgba(255,105,65,0.65)") : (major ? "#ffd48c" : "rgba(255,199,109,0.62)"),
        width: major ? 1.6 : 1,
      });
    }
    const labels = [[0, "-20"], [0.25, "-10"], [0.5, "-5"], [0.7, "0"], [1, "+3"]];
    for (const [t, label] of labels) {
      const a = start + (end - start) * Number(t);
      c.text(cx + Math.cos(a) * 54 - (String(label).length - 1) * 2.2, cy + Math.sin(a) * 54 - 3, String(label), {
        color: Number(t) === 1 ? "#ff8a60" : "#e7bd79", size: 8,
      });
    }
    const needle = start + (end - start) * v;
    c.line(cx, cy, cx + Math.cos(needle) * 68, cy + Math.sin(needle) * 68, { stroke: "rgba(255,100,35,0.20)", width: 5 });
    c.line(cx, cy, cx + Math.cos(needle) * 68, cy + Math.sin(needle) * 68, { stroke: "#ffb04f", width: 1.5 });
    c.circle(cx, cy, 5, { fill: "#160e08", stroke: "#bb8140", strokeWidth: 1 });
    c.circle(cx - 1, cy - 1, 1.5, { fill: "#f2c077" });
    c.text(75, 79, "VU", { color: "#d89a4d", size: 12 });
    c.text(10, 100, channel, { color: "#f0c078", size: 9 });
    c.text(142, 100, "dB", { color: "#9f743f", size: 8 });
    c.line(10, 9, 163, 9, { stroke: "rgba(255,235,193,0.16)", width: 1 });
  }} />;
}

function TransportButton({ x, label, width, onClick }: { x: number; label: string; width: number; onClick: () => void }) {
  return <div onClick={onClick} style={{
    position: "absolute", left: x, top: 224, width, height: 27,
    display: "flex", alignItems: "center", justifyContent: "center",
    background: "linear-gradient(180deg, #d6c29c 0%, #9e8762 100%)",
    color: "#352719", fontSize: label === "▶" ? 11 : 14, fontWeight: "bold",
    borderRadius: 4, borderWidth: 1, borderColor: "#6c573a",
    boxShadow: "0 2px 2px rgba(38,21,10,0.35)",
    _hover: { background: "linear-gradient(180deg, #ead8b4 0%, #b49b70 100%)" },
    _active: { background: "#8f7752" },
  }}><span>{label}</span></div>;
}

export default function Widget() {
  const time = useSource("system.time");
  const fft = useSource("audio.fft");
  const volume = useSource("audio.volume");
  const media = useSource("media.now_playing");
  const playPause = useAction("play_pause");
  const previous = useAction("previous");
  const next = useAction("next");
  const setVolume = useAction("set_volume");
  const toggleMute = useAction("toggle_mute");

  const bands = fft?.bands || [];
  const average = (from: number, to: number) => {
    const slice = bands.slice(from, to);
    return slice.length ? slice.reduce((a, b) => a + Number(b || 0), 0) / slice.length : 0;
  };
  const rms = Number(fft?.rms || 0);
  const peak = Number(fft?.peak || 0);
  const left = Math.min(1, Math.pow(rms * 0.55 + average(0, 6) * 0.30 + peak * 0.15, 0.72));
  const right = Math.min(1, Math.pow(rms * 0.30 + average(5, 16) * 0.55 + peak * 0.15, 0.72));
  const level = Math.max(0, Math.min(100, Number(volume?.volume ?? volume?.scalar * 100 ?? 0)));
  const playing = media?.status === "playing";
  const title = media?.active && media?.title ? String(media.title) : "NO PROGRAM SELECTED";
  const artist = media?.active && media?.artist ? String(media.artist) : "STEREO MONITOR";

  return <div style={{ width: W, height: H, position: "relative", overflow: "hidden", borderRadius: 17, background: "#26130d", fontFamily: "Arial" }}>
    <MaterialCanvas />

    <div style={{ position: "absolute", left: 31, top: 22, width: 180, height: 25, display: "flex", alignItems: "center" }}>
      <span style={{ color: "#342518", fontSize: 17, fontWeight: "bold", letterSpacing: 4 }}>KOHAKU</span>
    </div>
    <div style={{ position: "absolute", left: 31, top: 43, width: 220, height: 10 }}>
      <span style={{ color: "#5d4931", fontSize: 7, fontWeight: "bold", letterSpacing: 1.4 }}>PRECISION STEREO • MODEL SC-77</span>
    </div>
    <div style={{ position: "absolute", left: 216, top: 25, width: 126, height: 20, display: "flex", alignItems: "center", justifyContent: "center" }}>
      <span style={{ color: "#665037", fontSize: 7, fontWeight: "bold", letterSpacing: 1.1 }}>DUAL VU MONITOR</span>
    </div>
    <div style={{ position: "absolute", left: 437, top: 25, width: 246, height: 20, display: "flex", alignItems: "center", justifyContent: "space-between" }}>
      <span style={{ color: "#5b452e", fontSize: 8, fontWeight: "bold", letterSpacing: 1.2 }}>SOLID STATE / QUARTZ CLOCK</span>
      <span style={{ color: "#493420", fontSize: 8, fontWeight: "bold", letterSpacing: 1 }}>1977</span>
    </div>
    <div style={{ position: "absolute", left: 361, top: 28, width: 48, height: 16, display: "flex", flexDirection: "row", alignItems: "center", gap: 6 }}>
      <div style={{ width: 7, height: 7, borderRadius: 4, background: "#e58a27", boxShadow: "0 0 7px rgba(255,135,25,0.9)" }} />
      <span style={{ color: "#5b432b", fontSize: 7, fontWeight: "bold", letterSpacing: 0.8 }}>POWER</span>
    </div>

    <Meter x={29} channel="L" value={left} />
    <Meter x={215} channel="R" value={right} />

    <div style={{ position: "absolute", left: 424, top: 77, width: 185, height: 17 }}>
      <span style={{ color: "#a57236", fontSize: 8, fontWeight: "bold", letterSpacing: 2 }}>DESK CLOCK</span>
    </div>
    <div style={{ position: "absolute", left: 421, top: 91, width: 223, height: 66, display: "flex", alignItems: "center" }}>
      <span style={{ color: "#ffc36b", fontFamily: "Consolas", fontSize: 52, fontWeight: "normal", letterSpacing: 1, lineHeight: 58, fontVariant: "tabular-nums", textShadow: "0 0 9px rgba(255,132,24,0.72)" }}>{time?.timeHm || "--:--"}</span>
    </div>
    <div style={{ position: "absolute", left: 641, top: 107, width: 31, height: 28 }}>
      <span style={{ color: "#d78a35", fontFamily: "Consolas", fontSize: 18, lineHeight: 24, fontVariant: "tabular-nums", textShadow: "0 0 6px rgba(255,127,22,0.5)" }}>{time?.second || "00"}</span>
    </div>
    <div style={{ position: "absolute", left: 425, top: 159, width: 246, height: 16, display: "flex", justifyContent: "space-between" }}>
      <span style={{ color: "#d29449", fontSize: 9, letterSpacing: 1.4 }}>{String(time?.dateDisplay || "DATE UNKNOWN").toUpperCase()}</span>
      <span style={{ color: "#76502a", fontSize: 8, letterSpacing: 1 }}>24 H</span>
    </div>

    <TransportButton x={30} label="◀◀" width={37} onClick={() => previous({})} />
    <TransportButton x={73} label={playing ? "Ⅱ" : "▶"} width={37} onClick={() => playPause({})} />
    <TransportButton x={116} label="▶▶" width={37} onClick={() => next({})} />

    <div style={{ position: "absolute", left: 172, top: 214, width: 265, height: 16 }}>
      <span style={{ color: "#3d2b1b", fontSize: 11, fontWeight: "bold", letterSpacing: 0.4, maxLines: 1 }}>{title}</span>
    </div>
    <div style={{ position: "absolute", left: 172, top: 235, width: 265, height: 14 }}>
      <span style={{ color: "#6b5134", fontSize: 8, letterSpacing: 1, maxLines: 1 }}>{String(artist).toUpperCase()}</span>
    </div>
    <div style={{ position: "absolute", left: 172, top: 253, width: 70, height: 10 }}>
      <span style={{ color: playing ? "#8a4a1d" : "#6b5134", fontSize: 7, fontWeight: "bold", letterSpacing: 1 }}>{playing ? "● PLAYING" : "○ STANDBY"}</span>
    </div>

    <div style={{ position: "absolute", left: 466, top: 213, width: 86, height: 13 }}>
      <span style={{ color: "#5a422a", fontSize: 8, fontWeight: "bold", letterSpacing: 1.2 }}>OUTPUT LEVEL</span>
    </div>
    <div onClick={() => toggleMute({})} style={{ position: "absolute", left: 624, top: 209, width: 59, height: 20, display: "flex", alignItems: "center", justifyContent: "center", borderRadius: 3, background: volume?.muted ? "#9c4c29" : "#8e7753", borderWidth: 1, borderColor: "#695337", _hover: { background: "#b59a6e" } }}>
      <span style={{ color: "#f2dfbb", fontSize: 7, fontWeight: "bold", letterSpacing: 1 }}>{volume?.muted ? "MUTED" : "MUTE"}</span>
    </div>
    <div onDrag={(e) => setVolume({ volume: Math.round(Math.max(0, Math.min(1, Number(e.ratio || 0))) * 100) })} style={{ position: "absolute", left: 468, top: 238, width: 214, height: 15, display: "flex", alignItems: "center", paddingLeft: 3, paddingRight: 3, background: "#5c4931", borderRadius: 3, borderWidth: 1, borderColor: "#3e2e1d" }}>
      {level > 0 ? <div style={{ width: `${level}%`, height: 5, flexShrink: 0, background: volume?.muted ? "#7a5a3b" : "linear-gradient(90deg, #b56825 0%, #f4b553 100%)", borderRadius: 2, boxShadow: volume?.muted ? "none" : "0 0 5px rgba(240,143,41,0.55)" }} /> : null}
    </div>
    <canvas width={12} height={23} onDrag={(e) => setVolume({ volume: Math.round(Math.max(0, Math.min(1, Number(e.ratio || 0))) * 100) })} style={{ position: "absolute", left: 465 + 202 * level / 100, top: 234 }} draw={(c) => {
      c.roundRect(0, 1, 12, 21, 3, { fill: "#4b3925", stroke: "#2e2115", strokeWidth: 1 });
      c.roundRect(1.5, 1.5, 9, 19, 2, { fill: volume?.muted ? "#8e7b60" : "#dbc49a", stroke: "#f3e1bd", strokeWidth: 1 });
      for (let y = 7; y <= 15; y += 4) c.line(3, y, 9, y, { stroke: "#756044", width: 1 });
    }} />
    <div style={{ position: "absolute", left: 468, top: 257, width: 214, height: 10, display: "flex", justifyContent: "space-between" }}>
      <span style={{ color: "#6a5135", fontSize: 7 }}>0</span>
      <span style={{ color: "#6a5135", fontSize: 7 }}>{Math.round(level)} %</span>
      <span style={{ color: "#6a5135", fontSize: 7 }}>100</span>
    </div>
  </div>;
}
