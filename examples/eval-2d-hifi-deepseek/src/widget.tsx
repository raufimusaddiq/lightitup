// VU-770 — 1970s Japanese hi-fi analog VU meter + quartz desk clock.
// Pure Direct2D 2D elements only.

const W = 640;
const H = 300;

const clamp = (v, a, b) => (v < a ? a : v > b ? b : v);

const A0 = Math.PI * 1.17;
const A1 = Math.PI * 1.83;
const MAJOR = [
  [-20, 0.035], [-10, 0.205], [-7, 0.315], [-5, 0.405], [-3, 0.525],
  [-1, 0.66], [0, 0.748], [1, 0.832], [2, 0.916], [3, 0.985],
];
const MINOR = [0.12, 0.262, 0.36, 0.465, 0.595, 0.705, 0.79, 0.875, 0.95];

const needle = { L: 0.2, R: 0.2 };
const sent = { vol: -1, bright: -1 };

function drawPlate(ctx) {
  // vertical champagne sheen, painted line by line
  for (let y = 0; y < H; y += 1) {
    const t = y / H;
    const top = Math.exp(-Math.pow((t - 0.16) / 0.2, 2)) * 30;
    const mid = Math.exp(-Math.pow((t - 0.5) / 0.34, 2)) * 8;
    const foot = t > 0.93 ? (t - 0.93) * 260 : 0;
    const v = top + mid - foot;
    const r = Math.round(197 + v);
    const g = Math.round(184 + v * 0.96);
    const b = Math.round(157 + v * 0.82);
    ctx.line(0, y, W, y, { stroke: "rgb(" + r + "," + g + "," + b + ")", width: 1 });
  }
  // warm spill under the meter windows
  ctx.radialGlow(128, 168, 108, 66, { inner: "rgba(255,176,96,0.11)", outer: "rgba(255,176,96,0)" });
  ctx.radialGlow(512, 168, 108, 66, { inner: "rgba(255,176,96,0.11)", outer: "rgba(255,176,96,0)" });
  // brushed grain
  let seed = 1974;
  const rnd = () => {
    seed = (seed * 1103515245 + 12345) & 0x7fffffff;
    return seed / 0x7fffffff;
  };
  for (let i = 0; i < 300; i += 1) {
    const y = rnd() * H;
    const x = rnd() * W;
    const len = 24 + rnd() * 180;
    const light = rnd() > 0.48;
    ctx.line(x, y, Math.min(W, x + len), y, {
      stroke: light ? "rgba(255,255,255,0.055)" : "rgba(84,68,48,0.05)",
      width: 1,
    });
  }
  // top bevel + lower shadow rail
  ctx.line(6, 1.5, W - 6, 1.5, { stroke: "rgba(255,252,240,0.65)", width: 1.4 });
  ctx.line(6, H - 2, W - 6, H - 2, { stroke: "rgba(58,44,28,0.4)", width: 1.4 });
  ctx.line(1.5, 8, 1.5, H - 8, { stroke: "rgba(255,252,240,0.3)", width: 1.2 });
  // machined seam under the nameplate
  ctx.line(34, 33, W - 34, 33, { stroke: "rgba(72,56,36,0.38)", width: 1 });
  ctx.line(34, 34.2, W - 34, 34.2, { stroke: "rgba(255,251,238,0.4)", width: 1 });

  const screw = (x, y) => {
    ctx.circle(x, y, 5, { fill: "rgba(70,56,38,0.28)" });
    ctx.circle(x, y, 4.2, { fill: "#cabda2", stroke: "rgba(58,45,30,0.6)", strokeWidth: 1 });
    ctx.circle(x - 1.2, y - 1.2, 1.6, { fill: "rgba(255,251,238,0.5)" });
    ctx.line(x - 3.4, y + 1.4, x + 3.4, y - 1.4, { stroke: "rgba(48,38,26,0.8)", width: 1.3 });
  };
  screw(22, 16);
  screw(W - 22, 16);
  screw(22, H - 16);
  screw(W - 22, H - 16);
}

function drawVu(ctx, target, tag, nowMs) {
  const MW = 188;
  const MH = 168;
  const cur = needle[tag];
  const next = cur + (target - cur) * 0.34;
  needle[tag] = next;

  // chassis + smoked bezel
  ctx.roundRect(0, 0, MW, MH, 9, { fill: "#161210" });
  ctx.roundRect(2.5, 2.5, MW - 5, MH - 5, 7, { stroke: "rgba(255,246,224,0.16)", strokeWidth: 1 });
  // meter face
  ctx.roundRect(5, 5, MW - 10, MH - 10, 6, { fill: "#ecdfc1" });
  // warm backlight bloom (two layers to kill banding)
  ctx.radialGlow(MW / 2, MH - 40, 134, 128, {
    inner: "rgba(255,180,96,0.28)",
    outer: "rgba(255,150,52,0)",
  });
  ctx.radialGlow(MW / 2, MH - 42, 76, 72, {
    inner: "rgba(255,198,124,0.34)",
    outer: "rgba(255,150,52,0)",
  });
  // face shading
  ctx.rect(5, 5, MW - 10, 12, { fill: "rgba(96,74,44,0.16)" });
  ctx.rect(5, MH - 16, MW - 10, 11, { fill: "rgba(120,94,56,0.12)" });

  const cx = MW / 2;
  const cy = MH - 18;
  const R = 104;
  const ang = (t) => A0 + t * (A1 - A0);
  const at = (t, r) => [cx + Math.cos(ang(t)) * r, cy + Math.sin(ang(t)) * r];

  // arc scale
  ctx.arc(cx, cy, R, A0, A1, { stroke: "#4a3a26", width: 1.3 });
  ctx.arc(cx, cy, R - 13, A0, A1, { stroke: "rgba(74,58,38,0.55)", width: 1 });
  // red zone from +1 dB
  ctx.arc(cx, cy, R, ang(0.828), A1, { stroke: "#b2412b", width: 2.8, cap: "butt" });

  // minor ticks
  for (let i = 0; i < MINOR.length; i += 1) {
    const p0 = at(MINOR[i], R);
    const p1 = at(MINOR[i], R - 5);
    ctx.line(p0[0], p0[1], p1[0], p1[1], { stroke: "#5b4830", width: 1 });
  }
  // major ticks + numbers
  for (let i = 0; i < MAJOR.length; i += 1) {
    const t = MAJOR[i][1];
    const p0 = at(t, R);
    const p1 = at(t, R - 10);
    ctx.line(p0[0], p0[1], p1[0], p1[1], { stroke: "#3c2e1d", width: 1.6 });
    const label = String(MAJOR[i][0]);
    const pn = at(t, R - 22);
    ctx.text(pn[0] - label.length * 2.1, pn[1] + 2.6, label, {
      color: t >= 0.74 ? "#a5381f" : "#41321f",
      size: 6.5,
    });
  }

  // needle shadow
  const an = ang(clamp(next, 0, 1));
  const tipX = cx + Math.cos(an) * (R - 5);
  const tipY = cy + Math.sin(an) * (R - 5);
  ctx.line(cx + 1.5, cy + 2.5, tipX + 1.5, tipY + 2.5, { stroke: "rgba(40,28,14,0.18)", width: 3 });
  // counterweight
  ctx.line(cx, cy, cx - Math.cos(an) * 15, cy - Math.sin(an) * 15, { stroke: "#2a2016", width: 3 });
  // needle
  ctx.line(cx, cy, tipX, tipY, { stroke: "#1d150e", width: 2.3 });
  ctx.line(cx, cy, cx + Math.cos(an) * (R - 34), cy + Math.sin(an) * (R - 34), {
    stroke: "rgba(255,226,180,0.35)",
    width: 0.8,
  });
  // pivot hub
  ctx.circle(cx, cy, 7.5, { fill: "#bfae8d", stroke: "rgba(56,42,26,0.6)", strokeWidth: 1 });
  ctx.circle(cx, cy, 3.6, { fill: "#2b2118" });
  ctx.circle(cx - 1, cy - 1.2, 1.1, { fill: "rgba(255,246,226,0.6)" });

  // markers + labels
  ctx.text(14, 24, tag, { color: "#5d4a30", size: 12 });
  ctx.text(14, 37, "VU", { color: "#8a7350", size: 7.5 });
  // peak lamp
  const hot = next > 0.9;
  ctx.circle(MW - 15, 17, 3.4, {
    fill: hot ? "#ff6242" : "#6d3a2a",
    stroke: "rgba(30,20,14,0.55)",
    strokeWidth: 1,
  });
  if (hot) {
    ctx.radialGlow(MW - 15, 17, 14, 14, {
      inner: "rgba(255,96,60,0.5)",
      outer: "rgba(255,96,60,0)",
    });
  }

  // glass reflection
  ctx.line(16, -8, 74, MH + 8, { stroke: "rgba(255,255,255,0.1)", width: 16 });
  ctx.line(44, -8, 96, MH + 8, { stroke: "rgba(255,255,255,0.06)", width: 5 });
  ctx.line(6, 6, MW - 6, 6, { stroke: "rgba(255,255,255,0.35)", width: 1 });

  // tiny mains hum tremble for analog life
  needle[tag] += Math.sin(nowMs / 210) * 0.0006;
}

function drawSeconds(ctx, sec) {
  const w = 150;
  const h = 9;
  const n = 30;
  for (let i = 0; i < n; i += 1) {
    const on = i / n < sec / 60;
    ctx.rect((i * w) / n, 0, w / n - 2, h, {
      fill: on ? "#ffb45e" : "rgba(255,180,94,0.16)",
    });
  }
}

function pinch(ctx, x, y, w, h, dir) {
  const rows = 14;
  for (let i = 0; i < rows; i += 1) {
    const ww = w * (1 - Math.abs((2 * i) / (rows - 1) - 1));
    const x0 = dir > 0 ? x : x + w - ww;
    ctx.line(x0, y + i, x0 + ww, y + i, { stroke: "#33281a", width: 1 });
  }
}

function drawIcon(ctx, kind) {
  if (kind === "pause") {
    ctx.rect(10, 7, 4, 13, { fill: "#33281a" });
    ctx.rect(18, 7, 4, 13, { fill: "#33281a" });
  } else if (kind === "play") {
    pinch(ctx, 10, 7, 12, 14, 1);
  } else if (kind === "prev") {
    ctx.rect(8, 7, 3, 14, { fill: "#33281a" });
    pinch(ctx, 12, 7, 11, 14, -1);
  } else if (kind === "next") {
    pinch(ctx, 9, 7, 11, 14, 1);
    ctx.rect(21, 7, 3, 14, { fill: "#33281a" });
  } else if (kind === "mute" || kind === "unmute") {
    ctx.rect(8, 11, 5, 6, { fill: "#33281a" });
    pinch(ctx, 12, 8, 8, 12, 1);
    ctx.arc(22, 13.5, 4, -1.1, 1.1, { stroke: "#33281a", width: 1.4, cap: "round" });
    ctx.arc(22, 13.5, 7, -1.1, 1.1, { stroke: "#33281a", width: 1.2, cap: "round" });
    if (kind === "mute") ctx.line(25, 6, 31, 21, { stroke: "#a83c25", width: 1.8 });
  }
}

function drawKnob(ctx, value) {
  const S = 56;
  const cx = S / 2;
  const cy = S / 2;
  for (let i = 0; i <= 10; i += 1) {
    const a = ((-135 + i * 27) * Math.PI) / 180;
    const r1 = i % 5 === 0 ? 26 : 24.6;
    ctx.line(
      cx + Math.cos(a) * 22,
      cy + Math.sin(a) * 22,
      cx + Math.cos(a) * r1,
      cy + Math.sin(a) * r1,
      { stroke: i % 5 === 0 ? "rgba(64,49,31,0.55)" : "rgba(80,63,42,0.4)", width: 1 }
    );
  }
  ctx.circle(cx, cy, 20, { fill: "rgba(50,38,24,0.32)" });
  ctx.circle(cx, cy, 18.5, { fill: "#b9ab92", stroke: "#7c6b51", strokeWidth: 1 });
  ctx.circle(cx, cy, 13.5, { fill: "#c9bda4", stroke: "rgba(94,78,56,0.55)", strokeWidth: 1 });
  ctx.line(12, 13, 38, 8, { stroke: "rgba(255,252,240,0.28)", width: 2.5 });
  ctx.circle(15, 14, 1.4, { fill: "rgba(255,253,244,0.5)" });
  const a = ((-135 + 270 * clamp(value, 0, 1)) * Math.PI) / 180;
  ctx.circle(cx + Math.cos(a) * 9.5, cy + Math.sin(a) * 9.5, 2.2, { fill: "#8a5822" });
}

export default function Widget() {
  const time = useSource("system.time") || {};
  const fft = useSource("audio.fft") || {};
  const vol = useSource("audio.volume") || {};
  const bright = useSource("display.brightness") || {};
  const media = useSource("media.now_playing") || {};

  const setVolume = useAction("set_volume");
  const mute = useAction("toggle_mute");
  const playPause = useAction("play_pause");
  const next = useAction("next_track");
  const prev = useAction("prev_track");
  const setBrightness = useAction("set_brightness");

  const now = Number(time.unixMs || Date.now());
  const bands = fft.bands || [];
  const band = (i) => Number(bands[i] || 0);
  const rms = Number(fft.rms || 0);
  const peak = Number(fft.peak || 0);
  const targetL = clamp(0.15 + 0.62 * band(0) + 0.3 * band(1) + 0.18 * band(3) + 0.12 * rms, 0, 1.04);
  const targetR = clamp(0.15 + 0.62 * band(2) + 0.3 * band(4) + 0.18 * band(5) + 0.12 * rms, 0, 1.04);

  const volume = clamp(Number(vol.volume == null ? 62 : vol.volume), 0, 100);
  const muted = !!vol.muted;
  const brightness = clamp(Number(bright.percent == null ? 65 : bright.percent), 0, 100);
  const sec = Number(time.second == null ? 0 : time.second);
  const hour = String(time.hour == null ? "21" : time.hour);
  const minute = String(time.minute == null ? "47" : time.minute);
  const dateText = String(time.dateDisplay || "").toUpperCase();
  const playing = media.active && media.status === "playing";
  const track = media.active ? String(media.title || "UNKNOWN TRACK") : "NO SIGNAL · LINE IN";
  const artist = media.active ? String(media.artist || "") : "CONNECT A SOURCE";

  const onVolDrag = (e) => {
    const v = Math.round(clamp(e.ratio, 0, 1) * 100);
    if (Math.abs(v - sent.vol) >= 3) {
      sent.vol = v;
      setVolume({ volume: v });
    }
  };
  const onVolWheel = (e) => {
    const d = e.delta > 0 ? -4 : 4;
    setVolume({ volume: clamp(volume + d, 0, 100) });
  };
  const onBrightDrag = (e) => {
    const v = Math.round(clamp(e.ratio, 0, 1) * 100);
    if (Math.abs(v - sent.bright) >= 3) {
      sent.bright = v;
      setBrightness({ percent: v });
    }
  };

  const meterStyle = { width: 188, height: 168, boxShadow: "0 6px 16px rgba(0,0,0,0.35)" };
  const btn = {
    width: 32,
    height: 27,
    display: "flex",
    alignItems: "center",
    justifyContent: "center",
    borderRadius: 4,
    borderWidth: 1,
    borderColor: "#8b7a5e",
    background: "linear-gradient(180deg,#ded2bb,#b6a68b)",
    boxShadow: "0 1px 2px rgba(0,0,0,0.3)",
    _hover: { background: "linear-gradient(180deg,#e9dfcb,#c2b296)" },
    _active: { background: "linear-gradient(180deg,#a99a80,#c6b89d)" },
  };

  return (
    <div
      style={{
        width: W,
        height: H,
        display: "flex",
        flexDirection: "column",
        borderRadius: 12,
        overflow: "hidden",
        boxShadow: "0 20px 44px rgba(0,0,0,0.45)",
      }}
    >
      <canvas width={W} height={H} draw={drawPlate} style={{ position: "absolute", top: 0, left: 0, width: W, height: H }} />

      {/* walnut cheeks */}
      <div style={{ position: "absolute", top: 0, left: 0, width: 13, height: H, background: "linear-gradient(90deg,#33200f,#6c4527 45%,#482b18)" }} />
      <div style={{ position: "absolute", top: 0, left: 627, width: 13, height: H, background: "linear-gradient(270deg,#33200f,#6c4527 45%,#482b18)" }} />

      <div style={{ flexGrow: 1, display: "flex", flexDirection: "column", padding: "12px 34px 12px 34px" }}>
        {/* nameplate strip */}
        <div style={{ height: 20, display: "flex", flexDirection: "row", alignItems: "center", justifyContent: "space-between" }}>
          <div style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 7 }}>
            <div style={{ width: 7, height: 7, borderRadius: 4, background: "#ffb457", boxShadow: "0 0 9px 3px rgba(255,150,50,0.55)" }} />
            <span style={{ fontSize: 9, fontWeight: "semibold", letterSpacing: 2.6, color: "#463827" }}>VU-770</span>
            <span style={{ fontSize: 7.5, letterSpacing: 1.8, color: "#7d6a4f" }}>ANALOG</span>
          </div>
          <span style={{ fontSize: 7.5, letterSpacing: 4, color: "#8a7659" }}>STEREO HIGH FIDELITY</span>
          <span style={{ fontSize: 7.5, letterSpacing: 2.2, color: "#7d6a4f" }}>LIGHTITUP · TOKYO</span>
        </div>

        {/* main row */}
        <div style={{ height: 182, display: "flex", flexDirection: "row", alignItems: "center", gap: 10 }}>
          <div style={{ display: "flex", flexDirection: "column", alignItems: "center", width: 188 }}>
            <canvas width={188} height={168} draw={(ctx) => drawVu(ctx, targetL, "L", now)} style={meterStyle} />
          </div>

          {/* quartz clock window */}
          <div
            style={{
              width: 176,
              height: 168,
              borderRadius: 8,
              borderWidth: 1,
              borderColor: "#8d7b5e",
              background: "linear-gradient(180deg,#2b2219,#0e0a06)",
              display: "flex",
              flexDirection: "column",
              alignItems: "center",
              justifyContent: "center",
              gap: 5,
              padding: "8px 12px",
              boxShadow: "inset 0 2px 8px rgba(0,0,0,0.85)",
            }}
          >
            <span style={{ fontSize: 7.5, letterSpacing: 2.4, color: "#c08a45" }}>{dateText || "SAT · NOV 28"}</span>

            <div style={{ display: "flex", flexDirection: "row", alignItems: "center" }}>
              <span style={{ fontFamily: "Consolas", fontSize: 48, lineHeight: 49, letterSpacing: 1, color: "#ffc272", fontVariant: "tabular-nums", textShadow: "0 0 18px rgba(255,146,42,0.55)" }}>{hour}</span>
              <span style={{ fontFamily: "Consolas", fontSize: 46, lineHeight: 49, color: "#ffc272", opacity: sec % 2 === 0 ? 1 : 0.5, textShadow: "0 0 18px rgba(255,146,42,0.55)" }}>:</span>
              <span style={{ fontFamily: "Consolas", fontSize: 48, lineHeight: 49, letterSpacing: 1, color: "#ffc272", fontVariant: "tabular-nums", textShadow: "0 0 18px rgba(255,146,42,0.55)" }}>{minute}</span>
            </div>

            <canvas width={150} height={9} draw={(ctx) => drawSeconds(ctx, sec)} style={{ width: 150, height: 9 }} />

            <div style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 5, width: 150 }}>
              <div style={{ width: 5, height: 5, borderRadius: 3, background: playing ? "#ffb457" : "#4c3a26", boxShadow: playing ? "0 0 6px 2px rgba(255,160,60,0.5)" : undefined }} />
              <span style={{ fontSize: 8.5, letterSpacing: 0.6, color: playing ? "#e8ad63" : "#8a6c45", maxLines: 1 }}>{track}</span>
            </div>
            <span style={{ fontSize: 7.5, letterSpacing: 1.6, color: "#8a6c45", maxLines: 1 }}>{artist.toUpperCase()}</span>
          </div>

          <div style={{ display: "flex", flexDirection: "column", alignItems: "center", width: 188 }}>
            <canvas width={188} height={168} draw={(ctx) => drawVu(ctx, targetR, "R", now)} style={meterStyle} />
          </div>
        </div>

        {/* control deck */}
        <div style={{ flexGrow: 1, display: "flex", flexDirection: "row", alignItems: "center", gap: 12, paddingTop: 6 }}>
          {/* volume */}
          <div style={{ display: "flex", flexDirection: "column", gap: 3, width: 186 }}>
            <div style={{ display: "flex", flexDirection: "row", justifyContent: "space-between", alignItems: "center" }}>
              <span style={{ fontSize: 7, letterSpacing: 1.6, color: "#6d5a40" }}>VOLUME</span>
              <span style={{ fontSize: 8.5, fontFamily: "Consolas", color: muted ? "#a83c25" : "#6a4a22" }}>{muted ? "MUTED" : String(Math.round(volume)).padStart(2, "0")}</span>
            </div>
            <div
              style={{ width: 186, height: 14, position: "relative", display: "flex", alignItems: "center" }}
              onDrag={onVolDrag}
              onWheel={onVolWheel}
            >
              <div style={{ width: 186, height: 6, borderRadius: 3, background: "#2b2218", boxShadow: "inset 0 1px 2px rgba(0,0,0,0.8)" }} />
              <div style={{ position: "absolute", left: 0, top: 4, width: (volume / 100) * 186, height: 6, borderRadius: 3, background: "linear-gradient(90deg,#b87a2e,#ffc46b)", boxShadow: "0 0 7px rgba(255,160,60,0.5)" }} />
              <div
                style={{
                  position: "absolute",
                  left: (volume / 100) * 186 - 8,
                  top: 0,
                  width: 16,
                  height: 14,
                  borderRadius: 3,
                  borderWidth: 1,
                  borderColor: "#867455",
                  background: "linear-gradient(180deg,#f1e8d7,#b7a78c)",
                }}
              />
            </div>
          </div>

          <div onClick={() => mute()} style={{ ...btn, width: 34 }}>
            <canvas width={32} height={27} draw={(ctx) => drawIcon(ctx, muted ? "mute" : "unmute")} style={{ width: 32, height: 27 }} />
          </div>

          <div style={{ display: "flex", flexDirection: "row", gap: 4 }}>
            <div onClick={() => prev()} style={btn}>
              <canvas width={32} height={27} draw={(ctx) => drawIcon(ctx, "prev")} style={{ width: 32, height: 27 }} />
            </div>
            <div onClick={() => playPause()} style={btn}>
              <canvas width={32} height={27} draw={(ctx) => drawIcon(ctx, playing ? "pause" : "play")} style={{ width: 32, height: 27 }} />
            </div>
            <div onClick={() => next()} style={btn}>
              <canvas width={32} height={27} draw={(ctx) => drawIcon(ctx, "next")} style={{ width: 32, height: 27 }} />
            </div>
          </div>

          {/* display brightness knob */}
          <div style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 7 }} onDrag={onBrightDrag}>
            <canvas width={56} height={56} draw={(ctx) => drawKnob(ctx, brightness / 100)} style={{ width: 56, height: 56 }} />
            <div style={{ display: "flex", flexDirection: "column", gap: 1 }}>
              <span style={{ fontSize: 7, letterSpacing: 1.4, color: "#6d5a40" }}>DISP</span>
              <span style={{ fontSize: 9, fontFamily: "Consolas", color: "#6a4a22" }}>{String(Math.round(brightness))}</span>
            </div>
          </div>

          <div style={{ flexGrow: 1, display: "flex", flexDirection: "column", alignItems: "flex-end", gap: 2, justifyContent: "center" }}>
            <span style={{ fontSize: 7, letterSpacing: 2, color: "#8a7659" }}>48 kHz · DIRECT</span>
            <span style={{ fontSize: 7, letterSpacing: 2, color: "#8a7659" }}>NO. 0271</span>
          </div>
        </div>
      </div>

      {/* hairline bevel overlay */}
      <div style={{ position: "absolute", top: 1, left: 1, width: W - 2, height: H - 2, borderRadius: 11, borderWidth: 1, borderColor: "rgba(255,250,236,0.35)" }} />
    </div>
  );
}
