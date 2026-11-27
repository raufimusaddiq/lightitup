export default function MediaPill() {
  const now = useSource("media.now_playing") || {};
  const vol = useSource("audio.volume") || {};
  const fft = useSource("audio.fft") || {};
  const theme = useTheme();
  const accent = theme.accent || "#ff5a36";

  const title = now.title || "Nothing playing";
  const artist = now.artist || "Windows Media Session";
  const isPlaying = now.status === "playing";
  const volumePct = typeof vol.volume === "number" ? vol.volume : 50;
  const bands = Array.isArray(fft.bands) && fft.bands.length === 16
    ? fft.bands
    : [0.12, 0.24, 0.42, 0.36, 0.58, 0.72, 0.54, 0.48, 0.62, 0.44, 0.32, 0.28, 0.22, 0.18, 0.14, 0.10];

  return (
    <div
      key="media-card"
      style={{
        width: 360,
        height: 136,
        display: "flex",
        flexDirection: "column",
        justifyContent: "space-between",
        padding: 16,
        borderRadius: 16,
        background: "rgba(22, 22, 20, 0.70)",
        borderWidth: 1,
        borderColor: "rgba(255, 255, 255, 0.14)",
      }}
    >
      <div style={{ display: "flex", flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 12 }}>
        <div style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 12, flexGrow: 1 }}>
          {now.thumbnailDataUri ? (
            <img
              src={now.thumbnailDataUri}
              width={48}
              height={48}
              style={{ borderRadius: 10 }}
            />
          ) : (
            <svg
              width={44}
              height={44}
              path="M 22 4 C 31.9 4 40 12.1 40 22 C 40 31.9 31.9 40 22 40 C 12.1 40 4 31.9 4 22 C 4 12.1 12.1 4 22 4 Z"
              style={{ color: "rgba(255,255,255,0.08)", borderColor: accent, borderWidth: 1.5 }}
            />
          )}
          <div style={{ display: "flex", flexDirection: "column", gap: 2, width: 170 }}>
            <span style={{ fontSize: 14, fontWeight: "semibold", color: "#f6f5f1", maxLines: 1 }}>
              {title}
            </span>
            <span style={{ fontSize: 12, color: "rgba(246,245,241,0.58)", maxLines: 1 }}>
              {artist}
            </span>
          </div>
        </div>

        <div style={{ display: "flex", flexDirection: "row", gap: 8 }}>
          <div
            key="play-btn"
            onClick="action:play_pause"
            style={{
              width: 34,
              height: 34,
              borderRadius: 17,
              background: isPlaying ? accent : "rgba(255,255,255,0.12)",
              display: "flex",
              alignItems: "center",
              justifyContent: "center",
              _hover: { opacity: 0.9, transform: { scale: 1.06 } },
            }}
          >
            <span style={{ fontSize: 11, fontWeight: "bold", color: "#ffffff" }}>
              {isPlaying ? "II" : ">"}
            </span>
          </div>
          <div
            key="next-btn"
            onClick="action:next_track"
            style={{
              width: 34,
              height: 34,
              borderRadius: 17,
              background: "rgba(255,255,255,0.10)",
              display: "flex",
              alignItems: "center",
              justifyContent: "center",
              _hover: { background: "rgba(255,255,255,0.20)" },
            }}
          >
            <span style={{ fontSize: 11, fontWeight: "semibold", color: "#f6f5f1" }}>
              {">>"}
            </span>
          </div>
        </div>
      </div>

      <canvas
        width={328}
        height={22}
        draw={(ctx) => {
          ctx.bars(0, 0, 328, 22, bands, { gap: 4, radius: 2, fill: accent });
        }}
      />

      <div style={{ display: "flex", flexDirection: "row", alignItems: "center", gap: 10 }}>
        <span style={{ fontSize: 11, color: "rgba(246,245,241,0.62)", width: 42 }}>
          {`${volumePct}%`}
        </span>
        <slider
          key="vol-slider"
          width={276}
          height={20}
          min={0}
          max={100}
          value={volumePct}
          onWheel="action:adj_vol"
          onDrag="action:set_vol"
          style={{ color: accent }}
        />
      </div>
    </div>
  );
}
