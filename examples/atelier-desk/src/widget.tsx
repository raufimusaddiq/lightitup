export default function AtelierDesk() {
  const now = useSource("system.time");
  const cpu = useSource("system.cpu");
  const mem = useSource("system.memory");
  const net = useSource("system.network");
  const todos = useSource("todos");

  const timeHm = now?.timeHm ?? "09:41";
  const dateLabel = now?.dateDisplay ?? "Friday, November 27";

  const cpuPct = Math.round(cpu?.usage ?? 34);
  const memUsedGb = (mem?.usedGb ?? 14.7).toFixed(1);
  const memTotalGb = Math.round(mem?.totalGb ?? 32);
  const downRate = net?.downLabel ?? "142 MB/s";
  const upRate = net?.upLabel ?? "28 MB/s";

  const rawCores = Array.isArray(cpu?.cores) && cpu.cores.length > 0
    ? cpu.cores
    : [18, 36, 28, 62, 44, 24, 82, 58, 38, 68, 49, 31, 55, 42, 34, 22, 47, 64, 30, 52];
  const cores = Array.from({ length: 20 }, (_, i) => {
    const v = rawCores[i % rawCores.length] ?? 24;
    return Math.max(0.08, Math.min(1, v / 100));
  });
  let peakIdx = 0;
  for (let i = 1; i < cores.length; i++) {
    if (cores[i] > cores[peakIdx]) peakIdx = i;
  }

  const cpuSeries = Array.isArray(cpu?.history) && cpu.history.length >= 2
    ? cpu.history
    : [0.24, 0.29, 0.26, 0.44, 0.38, 0.56, 0.51, 0.68, 0.59, 0.74, 0.64, 0.79, 0.71, 0.63];
  const memSeries = Array.isArray(cpu?.memHistory) && cpu.memHistory.length >= 2
    ? cpu.memHistory
    : [0.36, 0.37, 0.38, 0.39, 0.41, 0.42, 0.41, 0.43, 0.44, 0.44, 0.45, 0.46, 0.46, 0.46];

  const items = Array.isArray(todos?.items) ? todos.items.slice(0, 4) : [];
  const totalTasks = todos?.total ?? items.length;
  const completedTasks = todos?.completed ?? items.filter((t) => t.checked).length;

  const leftCol = items.slice(0, 2);
  const rightCol = items.slice(2, 4);

  return (
    <div
      key="atelier-root"
      className="flex flex-row"
      style={{
        width: 780,
        height: 324,
        borderRadius: 22,
        background: "linear-gradient(155deg, rgba(16,18,22,0.72) 0%, rgba(10,12,15,0.62) 100%)",
        borderWidth: 1,
        borderColor: "rgba(255,255,255,0.18)",
        overflow: "hidden",
      }}
    >
      {/* Left Architectural Column: Monumental Time + Precision Core Histogram */}
      <div
        key="col-left"
        className="flex flex-col justify-between"
        style={{
          width: 312,
          height: 322,
          paddingLeft: 28,
          paddingRight: 28,
          paddingTop: 12,
          paddingBottom: 24,
        }}
      >
        <div className="flex flex-col" style={{ gap: 4 }}>
          <span
            style={{
              fontFamily: "Segoe UI Variable Display",
              fontSize: 80,
              fontWeight: 200,
              letterSpacing: -3.5,
              lineHeight: 1.0,
              fontVariant: "tabular-nums",
              color: "#F7F7F5",
            }}
          >
            {timeHm}
          </span>
          <span
            style={{
              fontFamily: "Segoe UI",
              fontSize: 15,
              fontWeight: 400,
              color: "rgba(247,247,245,0.68)",
            }}
          >
            {dateLabel}
          </span>
        </div>

        {/* Precision Per-Core Histogram & Tabular Readout */}
        <div className="flex flex-col" style={{ width: 256, gap: 12 }}>
          <canvas
            key="core-histogram"
            width={256}
            height={78}
            draw={(ctx) => {
              ctx.line(0, 12, 256, 12, { stroke: "rgba(255,255,255,0.08)", width: 1 });
              ctx.line(0, 42, 256, 42, { stroke: "rgba(255,255,255,0.08)", width: 1 });
              ctx.line(0, 72, 256, 72, { stroke: "rgba(255,255,255,0.22)", width: 1 });

              const count = cores.length;
              const gap = 5;
              const barW = (256 - gap * (count - 1)) / count;
              const maxH = 62;

              for (let i = 0; i < count; i++) {
                const bh = Math.max(4, cores[i] * maxH);
                const bx = i * (barW + gap);
                const by = 71 - bh;
                const isPeak = i === peakIdx;
                ctx.roundRect(bx, by, barW, bh, 2, {
                  fill: isPeak ? "#FF5A36" : "rgba(247,247,245,0.82)",
                });
              }
            }}
          />

          <div className="flex flex-row items-center justify-between" style={{ width: 256 }}>
            <div className="flex flex-col" style={{ gap: 2 }}>
              <span
                style={{
                  fontFamily: "Segoe UI",
                  fontSize: 13,
                  fontWeight: 400,
                  color: "rgba(247,247,245,0.64)",
                }}
              >
                Processor
              </span>
              <span
                style={{
                  fontFamily: "Segoe UI Variable Display",
                  fontSize: 20,
                  fontWeight: 600,
                  fontVariant: "tabular-nums",
                  color: "#F7F7F5",
                }}
              >
                {`${cpuPct}%`}
              </span>
            </div>

            <div className="flex flex-col items-end" style={{ gap: 2 }}>
              <span
                style={{
                  fontFamily: "Segoe UI",
                  fontSize: 13,
                  fontWeight: 400,
                  color: "rgba(247,247,245,0.64)",
                }}
              >
                Memory
              </span>
              <span
                style={{
                  fontFamily: "Segoe UI Variable Display",
                  fontSize: 20,
                  fontWeight: 600,
                  fontVariant: "tabular-nums",
                  color: "#F7F7F5",
                }}
              >
                {`${memUsedGb} / ${memTotalGb} GB`}
              </span>
            </div>
          </div>
        </div>
      </div>

      {/* Structural Vertical Glass Hairline */}
      <div style={{ width: 1, height: 322, background: "rgba(255,255,255,0.12)" }} />

      {/* Right Editorial Workspace: System Waveform + Open Task Grid */}
      <div
        key="col-right"
        className="flex flex-col"
        style={{
          width: 465,
          height: 322,
        }}
      >
        {/* Upper Band: Precision Load Curve */}
        <div
          key="band-waveform"
          className="flex flex-col justify-between"
          style={{
            width: 465,
            height: 184,
            paddingLeft: 28,
            paddingRight: 28,
            paddingTop: 22,
            paddingBottom: 18,
          }}
        >
          <div className="flex flex-row items-center justify-between" style={{ width: 409 }}>
            <span
              style={{
                fontFamily: "Segoe UI",
                fontSize: 15,
                fontWeight: 600,
                color: "#F7F7F5",
              }}
            >
              System load
            </span>
            <span
              style={{
                fontFamily: "Segoe UI",
                fontSize: 13,
                fontWeight: 400,
                fontVariant: "tabular-nums",
                color: "rgba(247,247,245,0.68)",
              }}
            >
              {`${downRate} down  ·  ${upRate} up`}
            </span>
          </div>

          <canvas
            key="load-curve"
            width={409}
            height={112}
            draw={(ctx) => {
              for (let r = 0; r <= 3; r++) {
                const gy = 10 + r * 30;
                ctx.line(0, gy, 409, gy, {
                  stroke: r === 3 ? "rgba(255,255,255,0.22)" : "rgba(255,255,255,0.08)",
                  width: 1,
                });
              }
              for (let t = 0; t <= 12; t++) {
                const tx = (408 * t) / 12;
                ctx.line(tx, 100, tx, 105, {
                  stroke: t % 3 === 0 ? "rgba(255,255,255,0.32)" : "rgba(255,255,255,0.12)",
                  width: 1,
                });
              }
              // Quiet white memory reference curve
              ctx.sparkline(2, 12, 401, 86, memSeries, {
                stroke: "rgba(247,247,245,0.34)",
                width: 1.5,
              });
              // Signal Vermilion primary load curve + soft wash + crisp terminal point
              ctx.sparkline(2, 10, 401, 88, cpuSeries, {
                stroke: "#FF5A36",
                fill: "linear-gradient(180deg, rgba(255,90,54,0.28) 0%, rgba(255,90,54,0.0) 100%)",
                width: 2.5,
                dot: "#FF5A36",
              });
            }}
          />
        </div>

        {/* Structural Horizontal Glass Hairline */}
        <div style={{ width: 465, height: 1, background: "rgba(255,255,255,0.12)" }} />

        {/* Lower Band: Open `fs` Markdown Tasks (zero nested cards) */}
        <div
          key="band-tasks"
          className="flex flex-col justify-between"
          style={{
            width: 465,
            height: 137,
            paddingLeft: 28,
            paddingRight: 28,
            paddingTop: 18,
            paddingBottom: 20,
          }}
        >
          <div className="flex flex-row items-center justify-between" style={{ width: 409 }}>
            <span
              style={{
                fontFamily: "Segoe UI",
                fontSize: 15,
                fontWeight: 600,
                color: "#F7F7F5",
              }}
            >
              Today&apos;s tasks
            </span>
            <span
              style={{
                fontFamily: "Segoe UI",
                fontSize: 13,
                fontWeight: 400,
                fontVariant: "tabular-nums",
                color: "rgba(247,247,245,0.68)",
              }}
            >
              {`${completedTasks} of ${totalTasks} complete`}
            </span>
          </div>

          <div className="flex flex-row" style={{ width: 409, gap: 20 }}>
            {[leftCol, rightCol].map((col, colIdx) => (
              <div
                key={`task-col-${colIdx}`}
                className="flex flex-col"
                style={{ width: 194, gap: 11 }}
              >
                {col.map((item, idx) => (
                  <div
                    key={`task-line-${item.line ?? `${colIdx}-${idx}`}`}
                    className="flex flex-row items-center"
                    onClick={`action:toggle_todo?line=${item.line}`}
                    style={{ width: 194, gap: 10 }}
                  >
                    <canvas
                      width={14}
                      height={14}
                      draw={(ctx) => {
                        if (item.checked) {
                          ctx.circle(7, 7, 6, { fill: "rgba(247,247,245,0.88)" });
                          ctx.line(4.2, 7.2, 6.2, 9.2, { stroke: "#14161A", width: 1.6 });
                          ctx.line(6.2, 9.2, 9.8, 5.0, { stroke: "#14161A", width: 1.6 });
                        } else {
                          ctx.circle(7, 7, 5.5, {
                            stroke: "#FF5A36",
                            strokeWidth: 1.6,
                          });
                        }
                      }}
                    />
                    <span
                      style={{
                        width: 170,
                        fontFamily: "Segoe UI",
                        fontSize: 13,
                        fontWeight: item.checked ? 400 : 500,
                        maxLines: 1,
                        color: item.checked
                          ? "rgba(247,247,245,0.56)"
                          : "#F7F7F5",
                      }}
                    >
                      {item.text}
                    </span>
                  </div>
                ))}
              </div>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}
