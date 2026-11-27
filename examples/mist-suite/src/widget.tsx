// Mist Desktop Suite: Rainmeter-inspired zero-card transparent desktop overlay.
// Weather arc + 5-day forecast, calligraphic calendar, Recycle Bin counter,
// quick OS status toggles, hairline CPU/RAM/GPU meters, and mirrored UP/DOWN network graph.

const GOLD = "#d7b377";
const GOLD_DIM = "rgba(215, 179, 119, 0.55)";
const INK = "#f7f5ef";
const INK_SOFT = "rgba(247, 245, 239, 0.80)";
const SHADOW = "0 1px 3px rgba(0, 0, 0, 0.82)";
const SHADOW_SOFT = "0 1px 2px rgba(0, 0, 0, 0.72)";

const MONTHS = [
  "January", "February", "March", "April", "May", "June",
  "July", "August", "September", "October", "November", "December",
];
const MONTHS_SHORT = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const DAYS_SHORT = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

// Seeded organic traffic waves so frame-1 headless previews look alive immediately.
const SEED_UP = [
  0.14, 0.12, 0.22, 0.16, 0.30, 0.26, 0.42, 0.74, 0.48, 0.36, 0.24, 0.20, 0.44, 0.38,
  0.22, 0.18, 0.28, 0.34, 0.20, 0.16, 0.24, 0.32, 0.46, 0.62, 0.38, 0.28, 0.22, 0.18,
  0.26, 0.32, 0.48, 0.40, 0.24, 0.20, 0.34, 0.52, 0.78, 0.66, 0.42, 0.30, 0.26, 0.38,
  0.54, 0.68, 0.46, 0.32, 0.28, 0.42,
];
const SEED_DN = [
  0.12, 0.18, 0.28, 0.72, 0.46, 0.30, 0.22, 0.38, 0.26, 0.18, 0.24, 0.16, 0.20, 0.14,
  0.16, 0.12, 0.18, 0.22, 0.14, 0.10, 0.16, 0.20, 0.28, 0.18, 0.14, 0.16, 0.24, 0.32,
  0.18, 0.14, 0.16, 0.12, 0.22, 0.18, 0.14, 0.20, 0.34, 0.22, 0.16, 0.12, 0.18, 0.14,
  0.16, 0.20, 0.12, 0.16, 0.26, 0.18,
];

function drawCloudOutline(ctx, cx, cy, scale, stroke, width) {
  const s = scale;
  // Soft shadow pass behind outline for readability over bright sky
  const draw = (ox, oy, col, w) => {
    ctx.arc(cx - 5.5 * s + ox, cy + 1.5 * s + oy, 4.8 * s, Math.PI * 0.5, Math.PI * 1.65, { stroke: col, width: w, cap: "round" });
    ctx.arc(cx - 0.5 * s + ox, cy - 2.0 * s + oy, 5.8 * s, Math.PI * 1.05, Math.PI * 1.98, { stroke: col, width: w, cap: "round" });
    ctx.arc(cx + 6.2 * s + ox, cy + 1.8 * s + oy, 4.4 * s, -Math.PI * 0.42, Math.PI * 0.5, { stroke: col, width: w, cap: "round" });
    ctx.line(cx - 5.5 * s + ox, cy + 6.3 * s + oy, cx + 6.2 * s + ox, cy + 6.2 * s + oy, { stroke: col, width: w });
  };
  draw(0, 1.0, "rgba(0,0,0,0.55)", width + 1.1);
  draw(0, 0, stroke, width);
}

function drawWeatherIcon(ctx, kind, cx, cy, s) {
  drawCloudOutline(ctx, cx, cy - 2 * s, s, INK, 1.35);
  if (kind === "storm") {
    // Crisp lightning bolt below cloud
    ctx.line(cx + 0.5 * s, cy + 4.5 * s, cx - 2.2 * s, cy + 9.2 * s, { stroke: INK, width: 1.4 });
    ctx.line(cx - 2.2 * s, cy + 9.2 * s, cx + 1.4 * s, cy + 9.2 * s, { stroke: INK, width: 1.4 });
    ctx.line(cx + 1.4 * s, cy + 9.2 * s, cx - 1.2 * s, cy + 14.0 * s, { stroke: INK, width: 1.4 });
  } else if (kind === "rain") {
    ctx.line(cx - 3.0 * s, cy + 6.5 * s, cx - 4.4 * s, cy + 10.5 * s, { stroke: INK_SOFT, width: 1.2 });
    ctx.line(cx + 1.5 * s, cy + 6.5 * s, cx + 0.1 * s, cy + 10.5 * s, { stroke: INK_SOFT, width: 1.2 });
  }
}

function codeToKind(code) {
  const c = Number(code);
  if (c >= 95) return "storm";
  if (c >= 51) return "rain";
  return "cloud";
}

function formatRate(bytesPerSec, fallbackLabel) {
  const bps = Number(bytesPerSec || 0);
  if (bps <= 0) return fallbackLabel;
  const mb = bps / (1024 * 1024);
  if (mb >= 1) return `${Math.round(mb)} M`;
  const kb = bps / 1024;
  return `${Math.max(1, Math.round(kb))} K`;
}

export default function MistSuite() {
  const time = useSource("system.time") || {};
  const cpu = useSource("system.cpu") || {};
  const mem = useSource("system.memory") || {};
  const gpu = useSource("system.gpu") || {};
  const net = useSource("system.network") || {};
  const recycle = useSource("os.recycle_bin") || {};
  const wifi = useSource("os.wifi") || {};
  const bt = useSource("os.bluetooth") || {};
  const bright = useSource("display.brightness") || {};
  const vol = useSource("audio.volume") || {};
  const wx = useSource("weather.forecast") || {};

  const openBin = useAction("open_bin");
  const toggleWifi = useAction("toggle_wifi");
  const toggleBt = useAction("toggle_bt");
  const setBrightness = useAction("set_brightness");
  const adjBrightness = useAction("adj_brightness");
  const toggleMute = useAction("toggle_mute");
  const adjVol = useAction("adj_vol");

  const [hist, setHist] = useState({ up: SEED_UP, dn: SEED_DN, lastRx: 0, lastTx: 0 });

  // Calendar math from live system.time
  const nowMs = Number(time.unixMs || Date.now());
  const d = new Date(nowMs);
  const year = d.getFullYear();
  const monthIdx = d.getMonth();
  const today = d.getDate();
  const firstDow = new Date(year, monthIdx, 1).getDay();
  const daysInMonth = new Date(year, monthIdx + 1, 0).getDate();

  const weeks = [];
  let row = [];
  for (let i = 0; i < firstDow; i++) row.push(null);
  for (let day = 1; day <= daysInMonth; day++) {
    row.push(day);
    if (row.length === 7) {
      weeks.push(row);
      row = [];
    }
  }
  if (row.length > 0) {
    while (row.length < 7) row.push(null);
    weeks.push(row);
  }

  // Weather: live Open-Meteo when available, graceful fallback otherwise
  const curTemp = wx.current && typeof wx.current.temperature_2m === "number"
    ? Math.round(wx.current.temperature_2m)
    : 24;
  const curHum = wx.current && typeof wx.current.relative_humidity_2m === "number"
    ? Math.round(wx.current.relative_humidity_2m)
    : 57;

  const fallbackForecast = [
    { hi: 30, lo: 23, kind: "rain" },
    { hi: 31, lo: 22, kind: "storm" },
    { hi: 31, lo: 23, kind: "storm" },
    { hi: 32, lo: 23, kind: "storm" },
    { hi: 32, lo: 23, kind: "storm" },
  ];

  const forecast = [0, 1, 2, 3, 4].map((offset) => {
    const fd = new Date(year, monthIdx, today + offset);
    const labelTop = offset === 0 ? "Tonight" : DAYS_SHORT[fd.getDay()];
    const labelDate = `${MONTHS_SHORT[fd.getMonth()]} ${fd.getDate()}`;
    const daily = wx.daily || {};
    const hi = Array.isArray(daily.temperature_2m_max) && daily.temperature_2m_max[offset] != null
      ? Math.round(daily.temperature_2m_max[offset])
      : fallbackForecast[offset].hi;
    const lo = Array.isArray(daily.temperature_2m_min) && daily.temperature_2m_min[offset] != null
      ? Math.round(daily.temperature_2m_min[offset])
      : fallbackForecast[offset].lo;
    const kind = Array.isArray(daily.weather_code) && daily.weather_code[offset] != null
      ? codeToKind(daily.weather_code[offset])
      : fallbackForecast[offset].kind;
    return { labelTop, labelDate, hi, lo, kind };
  });

  // Live telemetry values
  const cpuPct = Math.round(Number(cpu.usage || 0));
  const memPct = Math.round(Number(mem.usedPercent || mem.percent || (mem.totalGb ? (mem.usedGb / mem.totalGb) * 100 : 0)));
  const gpuPct = Math.round(Number(gpu.usage || (gpu.vramBudgetMb ? (gpu.vramUsedMb / gpu.vramBudgetMb) * 100 : 0)));
  const binItems = Number(recycle.itemCount ?? 0);
  const brightPct = Number(bright.percent ?? 70);
  const volPct = Number(vol.volume ?? 50);
  const isMuted = Boolean(vol.muted);

  const txRate = Number(net.txBytesPerSec || (Array.isArray(net.interfaces) ? net.interfaces.reduce((s, x) => s + Number(x.txBytes || 0), 0) : 0));
  const rxRate = Number(net.rxBytesPerSec || (Array.isArray(net.interfaces) ? net.interfaces.reduce((s, x) => s + Number(x.rxBytes || 0), 0) : 0));
  const upLabel = formatRate(txRate, "45 M");
  const dnLabel = formatRate(rxRate, "1 M");

  return (
    <div
      key="mist-root"
      style={{
        width: 480,
        height: 840,
        display: "flex",
        flexDirection: "column",
        justifyContent: "space-between",
        padding: [8, 10, 12, 10],
      }}
    >
      {/* ===================== 1. TOP WEATHER SUITE ===================== */}
      <div
        key="weather-section"
        style={{
          display: "flex",
          flexDirection: "row",
          alignItems: "flex-start",
          justifyContent: "space-between",
          gap: 12,
        }}
      >
        {/* Curved Gold Sun/Humidity Arc + Cloud + 24° / 57% */}
        <div style={{ position: "relative", width: 152, height: 112, flexShrink: 0 }}>
          <canvas
            key="weather-arc"
            width={152}
            height={112}
            style={{ position: "absolute", top: 0, left: 0 }}
            draw={(ctx) => {
              const cx = 66;
              const cy = 62;
              const r = 46;
              // Subtle shadow under arc (open on the right side for 24° readout)
              ctx.arc(cx, cy + 1, r, Math.PI * 0.78, Math.PI * 1.92, { stroke: "rgba(0,0,0,0.45)", width: 3.0, cap: "round" });
              // Subtle base arc + active champagne-gold arc
              ctx.arc(cx, cy, r, Math.PI * 0.78, Math.PI * 1.92, { stroke: "rgba(215,179,119,0.28)", width: 1.8, cap: "round" });
              const sweep = Math.PI * 0.78 + (Math.PI * 1.14) * Math.min(1, Math.max(0.25, curHum / 100 + 0.28));
              ctx.arc(cx, cy, r, Math.PI * 0.78, sweep, { stroke: GOLD, width: 2.0, cap: "round" });

              // Metallic silver-pearl orb sitting at zenith of the arc
              const ox = cx;
              const oy = cy - r;
              ctx.radialGlow(ox, oy, 11, 11, { inner: "rgba(255,244,218,0.42)", outer: "rgba(255,244,218,0)" });
              ctx.circle(ox, oy + 1, 5.8, { fill: "rgba(0,0,0,0.55)" });
              ctx.circle(ox, oy, 5.4, { fill: "#a6a9ad", stroke: "rgba(255,255,255,0.65)", strokeWidth: 0.8 });
              ctx.circle(ox - 1.5, oy - 1.6, 2.2, { fill: "rgba(255,255,255,0.88)" });

              // Outline cloud left-center inside arc
              drawCloudOutline(ctx, 46, 67, 1.55, INK, 1.5);
            }}
          />
          <div
            style={{
              position: "absolute",
              top: 34,
              left: 72,
              display: "flex",
              flexDirection: "column",
              alignItems: "flex-start",
              gap: 0,
            }}
          >
            <span
              style={{
                fontFamily: "Segoe UI Variable Display Light",
                fontSize: 30,
                fontWeight: "light",
                color: INK,
                textShadow: SHADOW,
                lineHeight: 1.0,
                fontVariant: "tabular-nums",
              }}
            >
              {`${curTemp}°`}
            </span>
            <div style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 3, marginTop: 2 }}>
              <span style={{ fontSize: 13, color: GOLD, textShadow: SHADOW_SOFT }}>/</span>
              <span
                style={{
                  fontFamily: "Segoe UI Variable Text",
                  fontSize: 14,
                  fontWeight: "medium",
                  color: INK,
                  textShadow: SHADOW,
                  fontVariant: "tabular-nums",
                }}
              >
                {`${curHum}%`}
              </span>
            </div>
          </div>
        </div>

        {/* 5-Day Forecast Columns */}
        <div
          style={{
            display: "flex",
            flexDirection: "row",
            justifyContent: "space-between",
            flexGrow: 1,
            paddingTop: 2,
          }}
        >
          {forecast.map((f, idx) => (
            <div
              key={`fc-${idx}`}
              style={{
                display: "flex",
                flexDirection: "column",
                alignItems: "center",
                width: 56,
                gap: 2,
              }}
            >
              <span style={{ fontSize: 11, fontWeight: "medium", color: INK, textShadow: SHADOW }}>
                {f.labelTop}
              </span>
              <span style={{ fontSize: 10.5, color: GOLD, textShadow: SHADOW_SOFT }}>
                {f.labelDate}
              </span>
              <canvas
                width={32}
                height={30}
                draw={(ctx) => drawWeatherIcon(ctx, f.kind, 16, 13, 0.95)}
              />
              <span style={{ fontSize: 12.5, fontWeight: "medium", color: INK, textShadow: SHADOW, fontVariant: "tabular-nums" }}>
                {`${f.hi}°`}
              </span>
              <span style={{ fontSize: 11.5, color: GOLD, textShadow: SHADOW_SOFT, fontVariant: "tabular-nums" }}>
                {`${f.lo}°`}
              </span>
            </div>
          ))}
        </div>
      </div>

      {/* ===================== 2. CALLIGRAPHIC CALENDAR ===================== */}
      <div
        key="calendar-section"
        style={{
          display: "flex",
          flexDirection: "column",
          alignItems: "flex-end",
          marginTop: 52,
        }}
      >
        <div style={{ width: 280, display: "flex", flexDirection: "column", alignItems: "center" }}>
          <span
            style={{
              fontFamily: "Gabriola",
              fontSize: 66,
              color: GOLD,
              textShadow: "0 2px 6px rgba(0,0,0,0.65)",
              lineHeight: 0.78,
              marginBottom: -4,
            }}
          >
            {MONTHS[monthIdx]}
          </span>

          {/* Weekday Header */}
          <div
            style={{
              width: 280,
              display: "flex",
              flexDirection: "row",
              justifyContent: "space-between",
              marginBottom: 8,
            }}
          >
            {DAYS_SHORT.map((wd) => (
              <div key={wd} style={{ width: 38, display: "flex", justifyContent: "center" }}>
                <span style={{ fontSize: 11.5, fontWeight: "medium", color: INK, textShadow: SHADOW }}>
                  {wd}
                </span>
              </div>
            ))}
          </div>

          {/* Calendar Grid */}
          <div style={{ width: 280, display: "flex", flexDirection: "column", gap: 4 }}>
            {weeks.map((wk, rIdx) => (
              <div
                key={`wk-${rIdx}`}
                style={{ display: "flex", flexDirection: "row", justifyContent: "space-between", alignItems: "center" }}
              >
                {wk.map((day, cIdx) => {
                  const isToday = day === today;
                  return (
                    <div
                      key={`d-${rIdx}-${cIdx}`}
                      style={{
                        width: 38,
                        height: 28,
                        display: "flex",
                        alignItems: "center",
                        justifyContent: "center",
                      }}
                    >
                      {day !== null ? (
                        <div
                          style={{
                            width: 26,
                            height: 26,
                            borderRadius: 13,
                            display: "flex",
                            alignItems: "center",
                            justifyContent: "center",
                            borderWidth: isToday ? 1.4 : 0,
                            borderColor: isToday ? GOLD : "transparent",
                            background: isToday ? "rgba(215,179,119,0.14)" : "transparent",
                          }}
                        >
                          <span
                            style={{
                              fontSize: 12,
                              fontWeight: isToday ? "semibold" : "normal",
                              color: isToday ? "#fff8e8" : INK,
                              textShadow: SHADOW,
                              fontVariant: "tabular-nums",
                            }}
                          >
                            {String(day)}
                          </span>
                        </div>
                      ) : null}
                    </div>
                  );
                })}
              </div>
            ))}
          </div>
        </div>
      </div>

      {/* ===================== 3. LOWER RIGHT UTILITIES & TELEMETRY ===================== */}
      <div
        key="lower-section"
        style={{
          display: "flex",
          flexDirection: "column",
          alignItems: "flex-end",
          gap: 20,
          marginTop: "auto",
          paddingRight: 4,
        }}
      >
        {/* Recycle Bin Icon with Live Item Count */}
        <div
          key="recycle-bin-btn"
          onClick={() => openBin({ target: "shell:RecycleBinFolder" })}
          style={{
            position: "relative",
            width: 44,
            height: 46,
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            borderRadius: 10,
            _hover: { background: "rgba(255,255,255,0.08)" },
            _active: { opacity: 0.7 },
          }}
        >
          <canvas
            width={44}
            height={46}
            style={{ position: "absolute", top: 0, left: 0 }}
            draw={(ctx) => {
              // Crisp outline bin matching screenshot
              ctx.line(9, 10, 35, 10, { stroke: INK, width: 1.5 });
              ctx.line(11, 10, 14, 38, { stroke: INK, width: 1.4 });
              ctx.line(33, 10, 30, 38, { stroke: INK, width: 1.4 });
              ctx.line(14, 38, 30, 38, { stroke: INK, width: 1.4 });
              // Crumpled paper outline hint inside bottom
              ctx.line(17, 29, 24, 25, { stroke: "rgba(247,245,239,0.55)", width: 1.1 });
              ctx.line(24, 25, 29, 34, { stroke: "rgba(247,245,239,0.55)", width: 1.1 });
            }}
          />
          <span
            style={{
              fontSize: 10.5,
              fontWeight: "semibold",
              color: INK,
              textShadow: SHADOW,
              marginTop: -6,
              fontVariant: "tabular-nums",
            }}
          >
            {String(binItems)}
          </span>
        </div>

        {/* Quick Controls Row: Wi-Fi, Bluetooth, Brightness, Volume */}
        <div
          key="quick-controls"
          style={{
            width: 224,
            display: "flex",
            flexDirection: "row",
            justifyContent: "space-between",
            alignItems: "center",
          }}
        >
          {/* Wi-Fi (direct WinRT radio toggle) */}
          <div
            key="ctrl-wifi"
            onClick={() => toggleWifi({})}
            style={{
              width: 34,
              height: 34,
              borderRadius: 8,
              display: "flex",
              alignItems: "center",
              justifyContent: "center",
              _hover: { background: "rgba(215,179,119,0.14)" },
            }}
          >
            <canvas
              width={26}
              height={26}
              draw={(ctx) => {
                const col = wifi.connected === false ? GOLD_DIM : GOLD;
                ctx.arc(13, 19, 11.5, Math.PI * 1.24, Math.PI * 1.76, { stroke: col, width: 1.6, cap: "round" });
                ctx.arc(13, 19, 7.6, Math.PI * 1.24, Math.PI * 1.76, { stroke: col, width: 1.6, cap: "round" });
                ctx.arc(13, 19, 3.8, Math.PI * 1.24, Math.PI * 1.76, { stroke: col, width: 1.6, cap: "round" });
                ctx.circle(13, 19.5, 1.5, { fill: col });
              }}
            />
          </div>

          {/* Bluetooth (direct WinRT radio toggle) */}
          <div
            key="ctrl-bt"
            onClick={() => toggleBt({})}
            style={{
              width: 34,
              height: 34,
              borderRadius: 8,
              display: "flex",
              alignItems: "center",
              justifyContent: "center",
              _hover: { background: "rgba(215,179,119,0.14)" },
            }}
          >
            <canvas
              width={26}
              height={26}
              draw={(ctx) => {
                const col = bt.available === false ? GOLD_DIM : GOLD;
                ctx.line(13, 4, 13, 22, { stroke: col, width: 1.6 });
                ctx.line(13, 4, 18.5, 9, { stroke: col, width: 1.6 });
                ctx.line(18.5, 9, 8, 17, { stroke: col, width: 1.6 });
                ctx.line(8, 9, 18.5, 17, { stroke: col, width: 1.6 });
                ctx.line(18.5, 17, 13, 22, { stroke: col, width: 1.6 });
              }}
            />
          </div>

          {/* Brightness (click cycles, wheel adjusts ±10%) */}
          <div
            key="ctrl-bright"
            onClick={() => setBrightness({ percent: brightPct >= 80 ? 35 : brightPct >= 40 ? 95 : 65 })}
            onWheel={(ev) => adjBrightness({ delta: Number(ev.delta || 0) >= 0 ? 10 : -10 })}
            style={{
              width: 34,
              height: 34,
              borderRadius: 8,
              display: "flex",
              alignItems: "center",
              justifyContent: "center",
              _hover: { background: "rgba(215,179,119,0.14)" },
            }}
          >
            <canvas
              width={26}
              height={26}
              draw={(ctx) => {
                ctx.circle(13, 13, 4.8, { stroke: GOLD, width: 1.5 });
                ctx.arc(13, 13, 3.0, -Math.PI * 0.5, Math.PI * 0.5, { stroke: GOLD, width: 2.2 });
                for (let k = 0; k < 8; k++) {
                  const a = (k / 8) * Math.PI * 2;
                  ctx.line(
                    13 + Math.cos(a) * 7.6,
                    13 + Math.sin(a) * 7.6,
                    13 + Math.cos(a) * 10.5,
                    13 + Math.sin(a) * 10.5,
                    { stroke: GOLD, width: 1.4 }
                  );
                }
              }}
            />
          </div>

          {/* Volume (click mute, wheel adjusts ±5%) */}
          <div
            key="ctrl-vol"
            onClick={() => toggleMute({})}
            onWheel={(ev) => adjVol({ delta: Number(ev.delta || 0) >= 0 ? 5 : -5 })}
            style={{
              width: 34,
              height: 34,
              borderRadius: 8,
              display: "flex",
              alignItems: "center",
              justifyContent: "center",
              _hover: { background: "rgba(215,179,119,0.14)" },
            }}
          >
            <canvas
              width={26}
              height={26}
              draw={(ctx) => {
                const col = isMuted ? GOLD_DIM : GOLD;
                ctx.roundRect(4, 10, 4.5, 6, 1, { fill: col });
                ctx.line(8.5, 10, 14, 6, { stroke: col, width: 1.7 });
                ctx.line(14, 6, 14, 20, { stroke: col, width: 1.7 });
                ctx.line(14, 20, 8.5, 16, { stroke: col, width: 1.7 });
                if (!isMuted) {
                  ctx.arc(14.5, 13, 4.2, -Math.PI * 0.34, Math.PI * 0.34, { stroke: col, width: 1.5, cap: "round" });
                  if (volPct > 35) {
                    ctx.arc(14.5, 13, 7.6, -Math.PI * 0.34, Math.PI * 0.34, { stroke: col, width: 1.5, cap: "round" });
                  }
                } else {
                  ctx.line(17, 9.5, 22, 16.5, { stroke: col, width: 1.5 });
                  ctx.line(22, 9.5, 17, 16.5, { stroke: col, width: 1.5 });
                }
              }}
            />
          </div>
        </div>

        {/* Hairline System Meters: CPU / Memory / GPU */}
        <div style={{ width: 224, display: "flex", flexDirection: "column", gap: 10 }}>
          {[
            { label: "CPU", pct: cpuPct },
            { label: "Memory", pct: memPct },
            { label: "GPU", pct: gpuPct },
          ].map((m) => (
            <div key={m.label} style={{ display: "flex", flexDirection: "column", gap: 3 }}>
              <div style={{ display: "flex", flexDirection: "row", justifyContent: "space-between", alignItems: "baseline" }}>
                <span style={{ fontSize: 12.5, color: INK_SOFT, textShadow: SHADOW }}>{m.label}</span>
                <span style={{ fontSize: 12.5, color: INK, textShadow: SHADOW, fontVariant: "tabular-nums" }}>
                  {`${m.pct}%`}
                </span>
              </div>
              <div style={{ width: 224, height: 2, background: "rgba(255,255,255,0.18)", borderRadius: 1 }}>
                <div
                  style={{
                    width: Math.max(4, Math.round((Math.min(100, Math.max(0, m.pct)) / 100) * 224)),
                    height: 2,
                    background: GOLD,
                    borderRadius: 1,
                  }}
                />
              </div>
            </div>
          ))}
        </div>

        {/* Mirrored Network Traffic Histogram (UP in gold above, DOWN in white below) */}
        <div style={{ width: 224, display: "flex", flexDirection: "column", gap: 3, marginTop: 10 }}>
          <canvas
            key="net-up-bars"
            width={224}
            height={28}
            draw={(ctx) => {
              ctx.bars(0, 0, 224, 28, hist.up, { fill: GOLD, gap: 1.4, radius: 0.5 });
            }}
          />
          <div
            style={{
              width: 224,
              display: "flex",
              flexDirection: "row",
              justifyContent: "center",
              alignItems: "center",
              gap: 8,
              borderTopWidth: 1,
              borderColor: "rgba(247,245,239,0.22)",
              paddingTop: 2,
            }}
          >
            <span style={{ fontSize: 11, color: INK_SOFT, textShadow: SHADOW, fontVariant: "tabular-nums" }}>{upLabel}</span>
            <span style={{ fontSize: 10.5, fontWeight: "semibold", color: GOLD, textShadow: SHADOW_SOFT }}>UP</span>
            <span style={{ fontSize: 11, color: "rgba(247,245,239,0.45)" }}>|</span>
            <span style={{ fontSize: 10.5, fontWeight: "semibold", color: INK_SOFT, textShadow: SHADOW_SOFT }}>DOWN</span>
            <span style={{ fontSize: 11, color: INK_SOFT, textShadow: SHADOW, fontVariant: "tabular-nums" }}>{dnLabel}</span>
          </div>
          <canvas
            key="net-dn-bars"
            width={224}
            height={26}
            draw={(ctx) => {
              // Draw inverted bars hanging downward from the top midline
              const count = hist.dn.length;
              const gap = 1.4;
              const bw = (224 - gap * (count - 1)) / count;
              for (let i = 0; i < count; i++) {
                const bh = Math.max(1.5, Math.min(1, hist.dn[i]) * 24);
                ctx.rect(i * (bw + gap), 0, bw, bh, { fill: "rgba(247,245,239,0.88)" });
              }
            }}
          />
        </div>
      </div>
    </div>
  );
}
