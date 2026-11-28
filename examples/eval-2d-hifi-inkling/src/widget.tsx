function avgOf(values: number[]) {
  if (!values || values.length === 0) return 0;
  let s = 0;
  for (let i = 0; i < values.length; i++) s += values[i] || 0;
  return Math.min(1, s / values.length);
}

export default function Widget() {
  const time = useSource("system.time");
  const fft = useSource("audio.fft");
  const vol = useSource("audio.volume");
  const media = useSource("media.now_playing");
  const cpu = useSource("system.cpu");
  const mem = useSource("system.memory");

  const setVolume = useAction("set_volume");
  const toggleMute = useAction("toggle_mute");
  const playPause = useAction("play_pause");

  const bands = (fft && fft.bands) ? fft.bands : [];
  const leftLevel = avgOf(bands.slice(0, 5));
  const rightLevel = avgOf(bands.slice(8, 16));
  const scaleIn = Math.min(1, leftLevel + (fft && fft.rms ? fft.rms * 0.35 : 0));
  const scaleInR = Math.min(1, rightLevel + (fft && fft.peak ? fft.peak * 0.35 : 0));

  const hour = time && time.hour ? time.hour : "00";
  const minute = time && time.minute ? time.minute : "00";
  const second = time && time.second ? time.second : "00";

  const mediaTitle = media && media.active && media.title ? media.title : "NO TRACK PLAYING";
  const mediaArtist = media && media.active && media.artist ? media.artist : "—";
  const playing = media && media.status === "playing";

  const drawMeter = (ctx, level, tag) => {
    const W = 176, H = 118;
    ctx.roundRect(2, 2, W - 4, H - 4, 10, { fill: "#f2e0b0", stroke: "#4a2f14", strokeWidth: 2 });
    ctx.radialGlow(W / 2, H * 0.78, W * 0.5, H * 0.55, { inner: "rgba(255,198,98,0.6)", outer: "rgba(255,198,98,0)" });

    const cx = W / 2, cy = H - 16, R = W * 0.40;
    const a0 = (200 * Math.PI) / 180, a1 = (340 * Math.PI) / 180;

    // scale arc + red zone
    ctx.arc(cx, cy, R, a0, a1, { stroke: "#5b3a1a", width: 1.5 });
    ctx.arc(cx, cy, R, a0 + (a1 - a0) * 0.8, a1, { stroke: "#a83a24", width: 4 });

    // ticks + labels
    const minorTicks = [0.125, 0.375, 0.625, 0.875];
    for (let i = 0; i < minorTicks.length; i++) {
      const a = a0 + (a1 - a0) * minorTicks[i];
      const c = Math.cos(a), s = Math.sin(a);
      ctx.line(cx + c * (R - 4), cy + s * (R - 4), cx + c * (R - 9), cy + s * (R - 9), { stroke: "#6b4d22", width: 1.2 });
    }
    const marks = [[0, "-20"], [0.25, "-10"], [0.5, "-5"], [0.75, "0"], [1, "+3"]];
    for (let i = 0; i < marks.length; i++) {
      const v = marks[i][0];
      const a = a0 + (a1 - a0) * v;
      const c = Math.cos(a), s = Math.sin(a);
      ctx.line(cx + c * (R - 4), cy + s * (R - 4), cx + c * (R - 12), cy + s * (R - 12), { stroke: "#4a2f14", width: 1.6 });
      ctx.text(cx + c * (R - 21) - 8, cy + s * (R - 21) - 3, marks[i][1], { color: "#4a2f14", size: 9 });
    }

    // needle
    const v = Math.max(0, Math.min(1, level));
    const a = a0 + (a1 - a0) * v;
    ctx.line(cx, cy, cx + Math.cos(a) * (R - 10), cy + Math.sin(a) * (R - 10), { stroke: "#2b1606", width: 2.4 });
    ctx.circle(cx, cy, 4.5, { fill: "#2b1606" });
    ctx.circle(cx, cy, 1.8, { fill: "#ffb347" });

    ctx.text(12, H - 13, "VU", { color: "#8a5a20", size: 10 });
    ctx.text(W - 26, H - 13, tag, { color: "#8a5a20", size: 9 });
  };

  return (
    <div style={{ width: 560, height: 254, borderRadius: 16, background: "linear-gradient(180deg, #3a2214 0%, #241207 62%, #170b04 100%)", padding: 10, boxShadow: "0 8px 26px rgba(0,0,0,0.6)", display: "flex", flexDirection: "column", overflow: "hidden", fontFamily: "Georgia" }}>
      <div style={{ width: "100%", height: "100%", borderRadius: 12, background: "linear-gradient(180deg, #efe2c0 0%, #e3d2a6 46%, #c9a96a 100%)", boxShadow: "0 2px 10px rgba(0,0,0,0.45)", display: "flex", flexDirection: "column", padding: 10, gap: 8 }}>

        {/* header */}
        <div style={{ display: "flex", flexDirection: "row", alignItems: "center", justifyContent: "space-between", height: 26, paddingLeft: 4, paddingRight: 4 }}>
          <span style={{ fontSize: 16, fontWeight: 700, letterSpacing: 5, color: "#43301a", fontFamily: "Georgia" }}>LIGHTITUP</span>
          <span style={{ fontSize: 9, letterSpacing: 2.5, color: "#6b4d22", fontFamily: "Georgia" }}>HI-FI VU DECK · STEREO</span>
          <div style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 10 }}>
            <div style={{ width: 8, height: 8, borderRadius: 4, background: "#ffb347", boxShadow: "0 0 7px 2px rgba(255,170,60,0.85)" }}></div>
            <span style={{ fontSize: 9, letterSpacing: 1.5, color: "#5a4220", fontFamily: "Georgia" }}>PWR</span>
          </div>
        </div>

        {/* meters + clock */}
        <div style={{ display: "flex", flexDirection: "row", alignItems: "center", justifyContent: "center", gap: 8, height: 140 }}>
          <div style={{ display: "flex", flexDirection: "column", alignItems: "center", gap: 3 }}>
            <canvas width={176} height={118} draw={(ctx) => drawMeter(ctx, scaleIn, "L")} />
            <span style={{ fontSize: 9, letterSpacing: 4, color: "#6b4d22", fontFamily: "Georgia" }}>LEFT</span>
          </div>

          <div style={{ display: "flex", flexDirection: "column", alignItems: "center", justifyContent: "center", alignSelf: "stretch", minWidth: 152, gap: 4, background: "linear-gradient(180deg, #2a170c 0%, #1d0f06 100%)", borderRadius: 10, borderWidth: 1, borderColor: "#1a0d05", boxShadow: "0 1px 0 rgba(255,255,255,0.12)", paddingTop: 8, paddingBottom: 8 }}>
            <span style={{ fontSize: 9, letterSpacing: 3, color: "#caa05a", fontFamily: "Consolas" }}>{time && time.weekdayShort ? time.weekdayShort.toUpperCase() : ""}</span>
            <span style={{ fontSize: 27, fontWeight: 700, color: "#ffc759", fontFamily: "Consolas", letterSpacing: 1, textShadow: "0 0 10px rgba(255,176,60,0.85)", maxLines: 1 }}>{hour}:{minute}<span style={{ fontSize: 15, opacity: 0.9 }}>:{second}</span></span>
            <span style={{ fontSize: 10, letterSpacing: 2, color: "#d8b06a", fontFamily: "Consolas", textShadow: "0 0 6px rgba(255,170,60,0.4)" }}>{time && time.dateDisplay ? time.dateDisplay.toUpperCase() : ""}</span>
          </div>

          <div style={{ display: "flex", flexDirection: "column", alignItems: "center", gap: 3 }}>
            <canvas width={176} height={118} draw={(ctx) => drawMeter(ctx, scaleInR, "R")} />
            <span style={{ fontSize: 9, letterSpacing: 4, color: "#6b4d22", fontFamily: "Georgia" }}>RIGHT</span>
          </div>
        </div>

        {/* footer strip */}
        <div style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 10, height: 46, background: "linear-gradient(180deg, #28160b 0%, #1b0e05 100%)", borderRadius: 9, borderWidth: 1, borderColor: "#140a04", paddingLeft: 10, paddingRight: 10, paddingTop: 6, paddingBottom: 6 }}>
          <div style={{ display: "flex", flexDirection: "column", gap: 2, width: 104 }}>
            <span style={{ fontSize: 8, letterSpacing: 2.5, color: "#c98d3a", fontFamily: "Consolas" }}>VOL {vol && vol.muted ? "MUTED" : Math.round(vol ? vol.volume : 0) + "%"}</span>
            <slider value={vol ? Math.round(vol.volume) : 0} min={0} max={100} step={1} onChange={(ev) => setVolume({ volume: Math.round(ev.value) })} style={{ width: 104, height: 12 }} />
          </div>

          <div style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 8, flexGrow: 1, overflow: "hidden", minWidth: 0 }}>
            <div onClick={() => playPause()} style={{ width: 30, height: 26, borderRadius: 6, background: "linear-gradient(180deg, #3a2413 0%, #221105 100%)", borderWidth: 1, borderColor: "#4a2f14", display: "flex", flexDirection: "row", alignItems: "center", justifyContent: "center", cursor: "pointer" }}>
              <span style={{ color: "#ffc759", fontSize: 11, fontFamily: "Consolas" }}>{playing ? "❚❚" : "▶"}</span>
            </div>
            <div style={{ display: "flex", flexDirection: "column", overflow: "hidden", minWidth: 0, flexGrow: 1 }}>
              <span style={{ fontSize: 11, color: "#f3d9a0", fontFamily: "Georgia", fontWeight: 600, maxLines: 1 }}>{mediaTitle}</span>
              <span style={{ fontSize: 9, color: "#8a6a3a", fontFamily: "Georgia", maxLines: 1 }}>{mediaArtist}</span>
            </div>
          </div>

          <div onClick={() => toggleMute()} style={{ display: "flex", flexDirection: "column", alignItems: "center", justifyContent: "center", width: 62, height: 32, borderRadius: 6, background: "linear-gradient(180deg, #3a2413 0%, #221105 100%)", borderWidth: 1, borderColor: "#4a2f14", cursor: "pointer", gap: 1 }}>
            <span style={{ fontSize: 8, letterSpacing: 2, color: "#c98d3a", fontFamily: "Consolas" }}>MUTE</span>
            <span style={{ fontSize: 10, color: vol && vol.muted ? "#ff7a4f" : "#ffd27a", fontFamily: "Consolas", fontWeight: 700 }}>{vol && vol.muted ? "OFF" : "ON"}</span>
          </div>

          <div style={{ display: "flex", flexDirection: "column", alignItems: "flex-end", gap: 1, minWidth: 78 }}>
            <span style={{ fontSize: 9, color: "#c98d3a", fontFamily: "Consolas" }}>CPU {cpu ? Math.round(cpu.usage) : 0}%</span>
            <span style={{ fontSize: 9, color: "#c98d3a", fontFamily: "Consolas" }}>MEM {mem ? Math.round(mem.usagePercent) : 0}%</span>
          </div>
        </div>
      </div>
    </div>
  );
}
