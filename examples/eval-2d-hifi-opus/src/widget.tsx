// 1970s Japanese hi-fi faceplate: twin backlit VU/PEAK meters around an amber phosphor clock.
const W = 660;
const H = 230;
const CHEEK = 22;
const PLATE_W = W - CHEEK * 2;
const METER_W = 190;
const METER_H = 132;

const AMBER = "#ffb23e";
const AMBER_GLOW = "0 0 8px rgba(255,150,40,0.9)";
const ENGRAVE = "#3a2c1c";
const FONT = "Bahnschrift";

const clamp01 = (v: number) => (v < 0 ? 0 : v > 1 ? 1 : v);
// VU scale is linear in amplitude: -20 dB at the left stop, +3 dB at the right stop.
const AMP_MIN = Math.pow(10, -20 / 20);
const AMP_MAX = Math.pow(10, 3 / 20);
const dbToT = (db: number) => (Math.pow(10, db / 20) - AMP_MIN) / (AMP_MAX - AMP_MIN);
const levelToT = (level: number) => clamp01((clamp01(level) * AMP_MAX - AMP_MIN) / (AMP_MAX - AMP_MIN));

function drawMeter(ctx: CanvasContext2D, t: number, label: string, sub: string) {
  const w = METER_W;
  const h = METER_H;
  // bezel + recessed shadow
  ctx.roundRect(0, 0, w, h, 6, { fill: "#140d07" });
  ctx.roundRect(1, 1, w - 2, h - 2, 5, { fill: "#2a1d10" });
  // backlit face
  const fx = 7, fy = 7, fw = w - 14, fh = h - 14;
  ctx.roundRect(fx, fy, fw, fh, 3, { fill: "#d89a4a" });
  ctx.radialGlow(w / 2, fy + fh * 0.62, fw * 0.62, fh * 0.75, { inner: "#fff0c8", outer: "rgba(255,214,140,0)" });

  const cx = w / 2;
  const cy = fy + fh + 38; // pivot sits below the window, like the real movement
  const R = 116;
  const SPAN = 0.6; // radians each side of vertical
  const ang = (tt: number) => -Math.PI / 2 - SPAN + tt * SPAN * 2;
  const pt = (a: number, r: number) => [cx + Math.cos(a) * r, cy + Math.sin(a) * r];
  const INK = "#2b1e10";
  const RED = "#b42a18";

  const tZero = dbToT(0);
  ctx.arc(cx, cy, R, ang(0), ang(tZero), { stroke: INK, width: 1.4 });
  ctx.arc(cx, cy, R, ang(tZero), ang(1), { stroke: RED, width: 1.4 });
  ctx.arc(cx, cy, R - 4, ang(tZero), ang(1), { stroke: "#c4321e", width: 6 });

  const labelled = [-20, -10, -7, -5, -3, 0, 1, 2, 3];
  for (const db of [-20, -10, -7, -5, -3, -2, -1, 0, 1, 2, 3]) {
    const a = ang(dbToT(db));
    const red = db > 0;
    const major = labelled.indexOf(db) >= 0;
    const [x1, y1] = pt(a, R);
    const [x2, y2] = pt(a, R + (major ? 8 : 5));
    ctx.line(x1, y1, x2, y2, { stroke: red ? RED : INK, width: major ? 1.6 : 1.1 });
    if (!major) continue;
    const txt = db > 0 ? "+" + db : String(Math.abs(db));
    const size = db === 0 ? 12 : 10;
    const [tx, ty] = pt(a, R + 16);
    ctx.text(tx - txt.length * size * 0.27, ty - size * 0.62, txt, { color: red ? RED : INK, size });
  }
  // fine minor ticks between -20 and -10
  for (const db of [-17, -15, -13, -12, -11]) {
    const a = ang(dbToT(db));
    const [x1, y1] = pt(a, R);
    const [x2, y2] = pt(a, R + 3);
    ctx.line(x1, y1, x2, y2, { stroke: INK, width: 0.8 });
  }
  // percent sub-scale under the arc
  ctx.arc(cx, cy, R - 12, ang(0), ang(tZero), { stroke: "rgba(43,30,16,0.55)", width: 0.8 });
  for (const p of [0, 20, 40, 60, 80, 100]) {
    const a = ang((p / 100) * tZero);
    const [x1, y1] = pt(a, R - 12);
    const [x2, y2] = pt(a, R - 16);
    ctx.line(x1, y1, x2, y2, { stroke: "rgba(43,30,16,0.7)", width: 0.9 });
  }
  for (const p of [0, 50, 100]) {
    const txt = String(p);
    const [tx, ty] = pt(ang((p / 100) * tZero), R - 23);
    ctx.text(tx - txt.length * 2.2, ty - 4, txt, { color: "rgba(43,30,16,0.7)", size: 7 });
  }
  ctx.text(fx + 7, fy + 4, "−", { color: INK, size: 13 });
  ctx.text(fx + fw - 14, fy + 4, "+", { color: RED, size: 13 });
  ctx.text(cx - label.length * 5.4, fy + 70, label, { color: INK, size: 18 });

  // needle with a soft cast shadow on the card
  const na = ang(t);
  const [nx, ny] = pt(na, R + 6);
  const [bx, by] = pt(na, 52);
  ctx.line(bx + 3, by + 2, nx + 3, ny + 3, { stroke: "rgba(70,35,0,0.20)", width: 2.2 });
  ctx.line(bx, by, nx, ny, { stroke: "#120a04", width: 1.5 });

  // pivot cowl
  ctx.roundRect(fx, fy + fh - 15, fw, 15, 2, { fill: "#1a110a" });
  ctx.text(fx + 7, fy + fh - 12, sub, { color: "#a07a48", size: 8 });
  ctx.text(fx + fw - 26, fy + fh - 12, "dB", { color: "#a07a48", size: 8 });
  // glass sheen
  ctx.rect(fx, fy, fw, fh * 0.3, { fill: "rgba(255,255,255,0.08)" });
}

function drawBrushed(ctx: CanvasContext2D, w: number, h: number) {
  for (let y = 0; y < h; y += 1) {
    const n = Math.sin(y * 12.9898) * 43758.5453;
    const r = n - Math.floor(n);
    ctx.line(0, y + 0.5, w, y + 0.5, { stroke: r > 0.5 ? `rgba(255,250,235,${(r - 0.5) * 0.28})` : `rgba(90,70,40,${r * 0.16})`, width: 1 });
  }
}

function drawScrew(ctx: CanvasContext2D, x: number, y: number, rot: number) {
  ctx.circle(x + 0.6, y + 1, 4.2, { fill: "rgba(60,40,15,0.35)" });
  ctx.circle(x, y, 4, { fill: "#d8c7a4", stroke: "#8a7656", strokeWidth: 0.8 });
  ctx.radialGlow(x - 1.2, y - 1.4, 3, 2.5, { inner: "rgba(255,255,255,0.7)", outer: "rgba(255,255,255,0)" });
  const dx = Math.cos(rot) * 2.8, dy = Math.sin(rot) * 2.8;
  ctx.line(x - dx, y - dy, x + dx, y + dy, { stroke: "#5a4630", width: 1 });
  ctx.line(x + dy, y - dx, x - dy, y + dx, { stroke: "#5a4630", width: 1 });
}

function drawWalnut(ctx: CanvasContext2D, w: number, h: number) {
  for (let x = 0; x < w; x += 1) {
    const n = Math.sin(x * 78.233 + 1.7) * 43758.5453;
    const r = n - Math.floor(n);
    ctx.line(x + 0.5, 0, x + 0.5, h, { stroke: r > 0.55 ? `rgba(20,8,2,${(r - 0.55) * 0.9})` : `rgba(160,100,60,${r * 0.12})`, width: 1 });
  }
}

function drawKnob(ctx: CanvasContext2D, v: number) {
  const c = 29;
  const a0 = Math.PI * 0.75;
  const a1 = Math.PI * 2.25;
  for (let i = 0; i <= 10; i++) {
    const a = a0 + (a1 - a0) * (i / 10);
    const r1 = 25, r2 = i % 5 === 0 ? 29 : 27.5;
    ctx.line(c + Math.cos(a) * r1, c + Math.sin(a) * r1, c + Math.cos(a) * r2, c + Math.sin(a) * r2, { stroke: ENGRAVE, width: i % 5 === 0 ? 1.4 : 0.9 });
  }
  ctx.circle(c + 1, c + 2.5, 21, { fill: "rgba(40,25,10,0.35)" }); // drop shadow
  ctx.circle(c, c, 21, { fill: "#3a2a18" });
  ctx.circle(c, c, 19.5, { fill: "#cdbb98" });
  // machined concentric rings
  for (let r = 18.5; r > 2; r -= 1.5) {
    const k = Math.sin(r * 3.1) * 0.5 + 0.5;
    ctx.circle(c, c, r, { stroke: k > 0.5 ? `rgba(255,250,235,${0.2 + k * 0.3})` : `rgba(90,70,40,${0.15 + k * 0.2})`, strokeWidth: 0.8 });
  }
  ctx.radialGlow(c - 6, c - 7, 12, 9, { inner: "rgba(255,255,255,0.45)", outer: "rgba(255,255,255,0)" });
  const a = a0 + (a1 - a0) * clamp01(v);
  ctx.line(c + Math.cos(a) * 7, c + Math.sin(a) * 7, c + Math.cos(a) * 17, c + Math.sin(a) * 17, { stroke: "#1a110a", width: 2.2 });
}

function Key(props: { label: string; onClick: () => void; led?: boolean }) {
  return (
    <div
      onClick={props.onClick}
      style={{
        display: "flex", flexDirection: "column", alignItems: "center", justifyContent: "center",
        width: 46, height: 24, borderRadius: 3,
        background: "linear-gradient(180deg, #f4ead6, #c9b693)",
        borderWidth: 1, borderColor: "#8a7656",
        boxShadow: "0 2px 2px rgba(40,25,10,0.45)",
        _hover: { background: "linear-gradient(180deg, #fff6e4, #d6c3a0)" },
        _active: { background: "linear-gradient(180deg, #c9b693, #e6d8bc)" },
      }}
    >
      <span style={{ fontFamily: FONT, fontSize: 9, fontWeight: 600, letterSpacing: 1.2, color: props.led ? "#c4321e" : ENGRAVE }}>{props.label}</span>
    </div>
  );
}

export default function HiFiMeter() {
  const time = useSource("system.time");
  const fft = useSource("audio.fft");
  const vol = useSource("audio.volume");
  const media = useSource("media.now_playing");
  const setVolume = useAction("set_volume");
  const toggleMute = useAction("toggle_mute");
  const playPause = useAction("play_pause");
  const next = useAction("next");
  const prev = useAction("prev");

  const now = new Date(Number((time && time.unixMs) || Date.now()));
  const hh = (time && time.hour) || String(now.getHours()).padStart(2, "0");
  const mm = (time && time.minute) || String(now.getMinutes()).padStart(2, "0");
  const ss = (time && time.second) || String(now.getSeconds()).padStart(2, "0");
  const date = ((time && time.dateDisplay) || "").toUpperCase();

  const rms = Number((fft && fft.rms) || 0);
  const peak = Number((fft && fft.peak) || 0);
  const vuT = levelToT(rms * 1.8);
  const pkT = levelToT(peak);

  const volPct = Math.round(Number((vol && vol.volume) ?? 0));
  const muted = !!(vol && vol.muted);
  const playing = media && media.active && media.status === "playing";
  const track = media && media.active && media.title ? `${media.title}${media.artist ? "  —  " + media.artist : ""}` : "NO SOURCE";

  return (
    <div style={{ width: W, height: H, display: "flex", flexDirection: "row", boxShadow: "0 8px 24px rgba(0,0,0,0.55)" }}>
      {/* left walnut cheek */}
      <div style={{ width: CHEEK, height: H, background: "linear-gradient(90deg, #2a170c, #6b4228, #4a2b17)", display: "flex", flexDirection: "column" }}>
        <canvas width={CHEEK} height={H} draw={(ctx) => drawWalnut(ctx, CHEEK, H)} />
      </div>

      {/* champagne brushed aluminum faceplate */}
      <div style={{ width: PLATE_W, height: H, position: "relative", display: "flex", flexDirection: "column", background: "linear-gradient(180deg, #efe3c8, #dccaa6 55%, #c8b48e)" }}>
        <div style={{ position: "absolute", left: 0, top: 0, width: PLATE_W, height: H, display: "flex" }}>
          <canvas width={PLATE_W} height={H} draw={(ctx) => { drawBrushed(ctx, PLATE_W, H); drawScrew(ctx, 8, 9, 0.3); drawScrew(ctx, PLATE_W - 8, 9, 1.1); drawScrew(ctx, 8, H - 9, 0.7); drawScrew(ctx, PLATE_W - 8, H - 9, 0.1); }} />
        </div>

        {/* meter row */}
        <div style={{ display: "flex", flexDirection: "row", alignItems: "center", justifyContent: "space-between", padding: [16, 14, 0, 14], height: 164 }}>
          <canvas width={METER_W} height={METER_H} draw={(ctx) => drawMeter(ctx, vuT, "VU", "L · AVERAGE")} />

          {/* amber phosphor clock window */}
          <div style={{ width: 196, height: METER_H, borderRadius: 6, background: "linear-gradient(180deg, #1c120a, #0d0805)", borderWidth: 1, borderColor: "#5a4630", display: "flex", flexDirection: "column", alignItems: "center", justifyContent: "center", position: "relative", fontFamily: FONT }}>
            <div style={{ position: "absolute", left: 0, top: 0, width: 196, height: METER_H, display: "flex" }}>
              <canvas width={196} height={METER_H} draw={(ctx) => ctx.radialGlow(98, 60, 90, 46, { inner: "rgba(255,140,30,0.16)", outer: "rgba(255,140,30,0)" })} />
            </div>
            {/* unlit phosphor segments, laid out identically to the lit readout below */}
            <div style={{ position: "absolute", left: 0, top: 0, width: 196, height: METER_H, display: "flex", flexDirection: "column", alignItems: "center", justifyContent: "center" }}>
              <span style={{ fontSize: 8, letterSpacing: 3, color: "rgba(0,0,0,0)" }}>QUARTZ · LOCAL</span>
              <div style={{ display: "flex", flexDirection: "row", alignItems: "flex-end" }}>
                <span style={{ fontSize: 58, fontWeight: 600, color: "rgba(255,150,50,0.07)", fontVariant: "tabular-nums" }}>88:88</span>
                <span style={{ fontSize: 18, fontWeight: 600, color: "rgba(255,150,50,0.07)", fontVariant: "tabular-nums", margin: [0, 0, 12, 4] }}>88</span>
              </div>
              <span style={{ fontSize: 12, letterSpacing: 2.5, color: "rgba(0,0,0,0)" }}>{date || " "}</span>
              <span style={{ fontSize: 9, letterSpacing: 1, color: "rgba(0,0,0,0)", maxLines: 1, maxWidth: 176, marginTop: 4 }}>{track}</span>
            </div>
            <span style={{ fontSize: 8, letterSpacing: 3, color: "#8a5a22" }}>QUARTZ · LOCAL</span>
            <div style={{ display: "flex", flexDirection: "row", alignItems: "flex-end" }}>
              <span style={{ fontSize: 58, fontWeight: 600, color: AMBER, textShadow: AMBER_GLOW, fontVariant: "tabular-nums" }}>{hh}:{mm}</span>
              <span style={{ fontSize: 18, fontWeight: 600, color: "#d98a2a", textShadow: AMBER_GLOW, fontVariant: "tabular-nums", margin: [0, 0, 12, 4] }}>{ss}</span>
            </div>
            <span style={{ fontSize: 12, letterSpacing: 2.5, color: "#e09a3a", textShadow: "0 0 5px rgba(255,140,30,0.7)" }}>{date}</span>
            <span style={{ fontSize: 9, letterSpacing: 1, color: "#9a6a2a", maxLines: 1, maxWidth: 176, marginTop: 4 }}>{track}</span>
          </div>

          <canvas width={METER_W} height={METER_H} draw={(ctx) => drawMeter(ctx, pkT, "PEAK", "R · PEAK HOLD")} />
        </div>

        {/* machined groove between meter bridge and control deck */}
        <div style={{ display: "flex", flexDirection: "column", margin: [0, 14, 0, 14] }}>
          <div style={{ height: 1, width: PLATE_W - 28, background: "rgba(80,60,30,0.45)" }} />
          <div style={{ height: 1, width: PLATE_W - 28, background: "rgba(255,250,235,0.7)" }} />
        </div>

        {/* control deck */}
        <div style={{ display: "flex", flexDirection: "row", alignItems: "center", justifyContent: "space-between", padding: [0, 18, 0, 18], height: 64, fontFamily: FONT }}>
          <div style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 10, width: 170 }}>
            <canvas width={14} height={14} draw={(ctx) => {
              ctx.radialGlow(7, 7, 7, 7, { inner: "rgba(255,170,50,0.9)", outer: "rgba(255,140,30,0)" });
              ctx.circle(7, 7, 3, { fill: "#ffcf7a", stroke: "#6a3a10", strokeWidth: 0.8 });
            }} />
            <div style={{ display: "flex", flexDirection: "column" }}>
              <span style={{ fontSize: 14, fontWeight: 700, letterSpacing: 3, color: ENGRAVE }}>AM-7700</span>
              <span style={{ fontSize: 7, letterSpacing: 1.6, color: "#6a5638" }}>STEREO INTEGRATED AMPLIFIER</span>
            </div>
          </div>
          <div style={{ display: "flex", flexDirection: "row", gap: 6, alignItems: "center" }}>
            <Key label="◀◀" onClick={() => prev({})} />
            <Key label={playing ? "❚❚" : "▶"} onClick={() => playPause({})} />
            <Key label="▶▶" onClick={() => next({})} />
            <Key label="MUTE" led={muted} onClick={() => toggleMute({})} />
          </div>
          <div style={{ display: "flex", flexDirection: "row", alignItems: "center", justifyContent: "flex-end", gap: 8, width: 170 }}>
            <div style={{ display: "flex", flexDirection: "column", alignItems: "flex-end" }}>
              <span style={{ fontSize: 7, letterSpacing: 2, color: "#6a5638" }}>VOLUME</span>
              <span style={{ fontSize: 15, fontWeight: 600, color: muted ? "#c4321e" : ENGRAVE, fontVariant: "tabular-nums" }}>{muted ? "MUTE" : volPct}</span>
            </div>
            <canvas
              width={58}
              height={58}
              onWheel={(ev) => setVolume({ volume: Math.max(0, Math.min(100, volPct + ((ev.delta || 0) > 0 ? 2 : -2))) })}
              onDrag={(ev) => setVolume({ volume: Math.round(clamp01(Number(ev.ratio || 0)) * 100) })}
              draw={(ctx) => drawKnob(ctx, volPct / 100)}
            />
          </div>
        </div>
      </div>

      {/* right walnut cheek */}
      <div style={{ width: CHEEK, height: H, background: "linear-gradient(90deg, #4a2b17, #6b4228, #2a170c)", display: "flex", flexDirection: "column" }}>
        <canvas width={CHEEK} height={H} draw={(ctx) => drawWalnut(ctx, CHEEK, H)} />
      </div>
    </div>
  );
}
