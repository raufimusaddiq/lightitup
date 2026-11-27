export default function MinimalClock() {
  const now = useSource("system.time");
  const cpu = useSource("system.cpu");
  const mem = useSource("system.memory");

  const cpuPct = Math.round(cpu?.usage ?? 0);
  const memPct = Math.round(mem?.usagePercent ?? 0);

  return (
    <div
      className="flex flex-col items-end justify-center p-5 rounded-3xl bg-black/55 border border-white/15"
      style={{
        width: 360,
        height: 176,
        gap: 10,
        boxShadow: "0 12px 32px rgba(0,0,0,0.45)",
      }}
    >
      <div className="flex flex-col items-end" style={{ gap: 2 }}>
        <span
          style={{
            fontFamily: "Segoe UI Variable Display",
            fontSize: 64,
            fontWeight: 200,
            letterSpacing: -2,
            fontVariant: "tabular-nums",
            color: "linear-gradient(180deg, #ffffff 25%, rgba(255,255,255,0.55) 100%)",
          }}
        >
          {now?.timeHm ?? "00:00"}
        </span>
        <span
          className="text-xs font-medium tracking-widest text-white/75"
          style={{ fontFamily: "Segoe UI" }}
        >
          {(now?.dateDisplay ?? "LIGHTITUP").toUpperCase()}
        </span>
      </div>

      <div className="flex flex-row items-center justify-between w-full pt-2" style={{ gap: 12 }}>
        <canvas
          width={140}
          height={18}
          draw={(ctx) => {
            const bars = (cpu?.cores ?? []).slice(0, 12).map((v) => Math.max(0.08, v / 100));
            const fallback = bars.length > 0 ? bars : [0.2, 0.45, 0.3, 0.65, 0.5, 0.35, 0.4, 0.25];
            ctx.bars(0, 0, 140, 18, fallback, {
              gap: 3,
              radius: 2,
              fill: "linear-gradient(180deg, #7aa2f7 0%, #38bdf8 100%)",
            });
          }}
        />
        <span
          className="text-xs font-medium text-white/80 tabular-nums"
          style={{ fontFamily: "Consolas" }}
        >
          {`CPU ${cpuPct}%  ·  RAM ${memPct}%`}
        </span>
      </div>
    </div>
  );
}
