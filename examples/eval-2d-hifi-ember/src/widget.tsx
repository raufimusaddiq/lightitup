export default function HiFiEmber() {
  const t = useSource("system.time") as any;
  const fft = useSource("audio.fft") as any;
  const vol = useSource("audio.volume") as any;
  const media = useSource("media.now_playing") as any;
  const cpu = useSource("system.cpu") as any;

  const bands: number[] = (fft && fft.bands) ? fft.bands : [0.08,0.28,0.52,0.32,0.22,0.38,0.16,0.30,0.11,0.18,0.09,0.06,0.04,0.02,0.015,0.01];
  const rms: number = (fft && fft.rms) ? fft.rms : 0.34;
  const hour = (t && t.hour) ? String(t.hour).padStart(2,"0") : "14";
  const minute = (t && t.minute) ? String(t.minute).padStart(2,"0") : "22";
  const sec = (t && t.second) ? String(t.second).padStart(2,"0") : "24";
  const dateDisplay = (t && t.dateDisplay) ? String(t.dateDisplay).toUpperCase() : "SAT · NOV 28";
  const weekdayShort = (t && t.weekdayShort) ? t.weekdayShort : "SAT";
  const cpuUsage = cpu ? cpu.usage : 0.22;

  const playPause = useAction("play_pause");
  const nextTrack = useAction("next_track");
  const prevTrack = useAction("prev_track");
  const toggleMute = useAction("toggle_mute");

  const leftLevel = Math.min(1, (bands[1]||0)*1.4 + (bands[2]||0)*1.0 + rms*0.5);
  const rightLevel = Math.min(1, (bands[5]||0)*1.3 + (bands[6]||0)*0.9 + rms*0.4 + cpuUsage*0.12);
  const tapeNum = String(Math.floor(((t && t.unixMs ? t.unixMs : Date.now())/120)%1000)).padStart(3,"0");

  return (
    <div style={{
      width: 520, height: 260,
      display: "flex", flexDirection: "column",
      position: "relative",
      borderRadius: 10,
      overflow: "hidden",
      background: "#1E1710",
    }}>
      {/* Full background: wood + aluminum in single canvas, no clipped abs nodes */}
      <canvas width={520} height={260} style={{ position: "absolute", top: 0, left: 0, width: 520, height: 260 }}
        draw={(ctx: any) => {
          // outer frame
          ctx.rect(0,0,520,260,{ fill:"#1B1510" });
          // walnut - left 20px
          ctx.rect(0,0,20,260,{ fill:"#4E3829" });
          ctx.rect(0,0,20,260,{ fill:"#6B4E3A" });
          ctx.rect(2,8,16,244,{ fill:"rgba(0,0,0,0.28)" });
          ctx.rect(3,14,4,232,{ fill:"rgba(255,200,160,0.07)" });
          ctx.rect(12,14,3,232,{ fill:"rgba(0,0,0,0.18)" });
          ctx.rect(0,0,3,260,{ fill:"rgba(120,90,60,0.25)" });
          // walnut right
          ctx.rect(500,0,20,260,{ fill:"#4E3829" });
          ctx.rect(500,0,20,260,{ fill:"#6B4E3A" });
          ctx.rect(502,8,16,244,{ fill:"rgba(0,0,0,0.28)" });
          ctx.rect(513,14,4,232,{ fill:"rgba(255,200,160,0.07)" });
          ctx.rect(505,14,3,232,{ fill:"rgba(0,0,0,0.18)" });
          ctx.rect(517,0,3,260,{ fill:"rgba(120,90,60,0.25)" });
          // top rail
          ctx.rect(20,0,480,10,{ fill:"#121010" });
          ctx.rect(30,4,80,1,{ fill:"rgba(255,150,50,0.14)" });
          // aluminum main
          ctx.rect(20,10,480,242,{ fill:"#D7C9AE" });
          ctx.rect(20,10,480,28,{ fill:"rgba(255,244,220,0.56)" });
          ctx.rect(20,38,480,8,{ fill:"rgba(255,244,220,0.16)" });
          ctx.rect(20,234,480,18,{ fill:"rgba(60,48,36,0.13)" });
          ctx.rect(20,10,480,1,{ fill:"rgba(255,255,230,0.70)" });
          // brushed
          for (let i=0;i<300;i++) {
            const yy=14+Math.random()*228;
            const dark=Math.random()>0.5;
            const a=dark?0.05+Math.random()*0.09:0.05+Math.random()*0.11;
            const w=24+Math.random()*420;
            const x=20+Math.random()*(480-w);
            ctx.line(x,yy,x+w,yy,{ stroke: dark?`rgba(32,24,16,${a})`:`rgba(255,250,230,${a})`, width:0.5 });
          }
          // center seam
          ctx.rect(294,24,1,212,{ fill:"rgba(0,0,0,0.11)" });
          ctx.rect(295,24,1,212,{ fill:"rgba(255,255,220,0.48)" });
          // bottom edge
          ctx.rect(20,251,480,1,{ fill:"rgba(0,0,0,0.22)" });
        }}
      />

      {/* Header row 30 high */}
      <div style={{ width: 520, height: 34, display: "flex", flexDirection: "row", alignItems: "center", paddingLeft: 28, paddingRight: 28, position: "relative", zIndex: 2 }}>
        <span style={{ fontSize: 14, fontWeight: 800, letterSpacing: 2.2, color: "#1C1510" }}>AUREX</span>
        <span style={{ fontSize: 6, fontWeight: 800, letterSpacing: 1.3, color: "#6A5A48", marginLeft: 6 }}>SC-770 · QUARTZ SYNTHESIZER</span>
        <div style={{ width: 20, height: 1 }} />
        <div style={{ width: 80, height: 12, display: "flex", flexDirection: "row", gap: 6, alignItems: "center", marginLeft: 12 }}>
          <div style={{ width: 7, height: 7, borderRadius: 4, background: (media&&media.active)?"#FF3415":"#7A6A5E" }} />
          <span style={{ fontSize: 5, fontWeight: 800, color: "#3A2E22" }}>STEREO</span>
          <div style={{ width: 7, height: 7, borderRadius: 4, background: "#2BE65E", marginLeft: 2 }} />
          <span style={{ fontSize: 5, fontWeight: 800, color: "#3A2E22" }}>POWER</span>
        </div>
        <div style={{ flexGrow: 1, height: 1 }} />
        <span style={{ fontSize: 5, fontWeight: 700, letterSpacing: 1, color: "rgba(0,0,0,0.30)" }}>MONO / STEREO</span>
      </div>

      {/* Body row */}
      <div style={{ width: 520, height: 226, display: "flex", flexDirection: "row", position: "relative", zIndex: 2 }}>

        {/* LEFT 298 */}
        <div style={{ width: 298, height: 226, display: "flex", flexDirection: "column", paddingLeft: 28, paddingRight: 12 }}>
          {/* amber */}
          <div style={{
            width: 258, height: 114,
            background: "linear-gradient(180deg, #0E0A04 0%, #1B1308 14%, #21180C 50%, #1B1308 86%, #0D0903 100%)",
            borderRadius: 5, borderWidth: 1, borderColor: "#000",
            display: "flex", flexDirection: "column", overflow: "hidden", position: "relative"
          }}>
            <canvas width={258} height={114} style={{ position: "absolute", top: 0, left: 0, width: 258, height: 114 }}
              draw={(ctx: any) => {
                ctx.radialGlow(129,56,172,86,{ inner:"rgba(255,126,22,0.14)", outer:"rgba(0,0,0,0)" });
                for(let y=0;y<114;y+=3) ctx.rect(0,y,258,1,{ fill:`rgba(255,124,24,${0.022+Math.sin(y*0.4)*0.01})` });
                ctx.rect(0,0,258,1,{ fill:"rgba(255,150,50,0.10)" });
              }}
            />
            <div style={{ width: 258, height: 60, display: "flex", flexDirection: "row", alignItems: "center", paddingLeft: 14, paddingTop: 10 }}>
              <span style={{ fontSize: 42, fontWeight: 300, color: "#FFB05C", fontFamily: "Consolas, monospace", textShadow: "0 0 14px rgba(255,140,40,0.95)", lineHeight: 1 }}>{hour}</span>
              <span style={{ fontSize: 42, fontWeight: 300, color: "#FFC07A", fontFamily: "Consolas, monospace", textShadow: "0 0 16px rgba(255,160,70,1)", lineHeight: 1, marginLeft: 1 }}>:</span>
              <span style={{ fontSize: 42, fontWeight: 300, color: "#FFD8A0", fontFamily: "Consolas, monospace", textShadow: "0 0 18px rgba(255,200,130,1)", lineHeight: 1, marginLeft: 1 }}>{minute}</span>
              <div style={{ width: 32, height: 36, display: "flex", flexDirection: "column", marginLeft: 8 }}>
                <span style={{ fontSize: 11, fontWeight: 600, color: "#FF8E2E", fontFamily: "Consolas, monospace", textShadow: "0 0 7px rgba(255,130,30,0.9)" }}>{sec}</span>
                <span style={{ fontSize: 6, fontWeight: 800, letterSpacing: 1, color: "rgba(255,180,100,0.52)", marginTop: 1 }}>{weekdayShort}</span>
              </div>
              <div style={{ width: 32, height: 32, display: "flex", alignItems: "center", justifyContent: "center", marginLeft: 6 }}>
                <div style={{ width: 28, height: 28, borderRadius: 2, background: "rgba(255,130,20,0.07)", borderWidth: 1, borderColor: "rgba(255,130,20,0.13)", display: "flex", flexDirection: "column", alignItems: "center", justifyContent: "center" }}>
                  <span style={{ fontSize: 5, fontWeight: 800, color: "rgba(255,180,110,0.5)" }}>kHz</span>
                  <span style={{ fontSize: 8, fontWeight: 700, color: "rgba(255,190,120,0.7)", fontFamily: "Consolas, monospace" }}>19</span>
                </div>
              </div>
            </div>
            <div style={{ width: 258, height: 14, display: "flex", flexDirection: "row", justifyContent: "space-between", paddingLeft: 14, paddingRight: 12, alignItems: "center" }}>
              <span style={{ fontSize: 6.5, letterSpacing: 1.6, fontWeight: 800, color: "rgba(255,190,125,0.55)" }}>{dateDisplay}</span>
              <div style={{ width: 90, height: 8, display: "flex", flexDirection: "row", alignItems: "center", gap: 4, justifyContent: "flex-end" }}>
                <span style={{ fontSize: 4.5, letterSpacing: 1, color: "rgba(255,170,90,0.42)", fontWeight: 800 }}>QUARTZ LOCK</span>
                <div style={{ width: 4, height: 4, borderRadius: 2, background: "#FFA01E" }} />
              </div>
            </div>
            <div style={{ width: 230, height: 1, background: "rgba(255,130,30,0.15)", marginLeft: 14, marginTop: 4 }} />
            <div style={{ width: 258, height: 18, display: "flex", flexDirection: "row", alignItems: "center", paddingLeft: 14, paddingRight: 10 }}>
              <span style={{ fontSize: 6.5, fontWeight: 700, color: (media&&media.active)?"rgba(255,210,150,0.88)":"rgba(255,180,110,0.32)", width: 164 }}>
                {(media&&media.active)?"♪ "+String(media.artist||"").toUpperCase().substring(0,14)+" — "+String(media.title||"").substring(0,16):"—  NO STEREO SIGNAL  —"}
              </span>
              <canvas width={60} height={10} style={{ width: 60, height: 10, marginLeft: 6 }}
                draw={(ctx: any) => { ctx.bars(0,0,60,10,bands.slice(0,8),{ fill:"#FF9B34", gap:1, radius:1 }); }}
              />
            </div>
          </div>

          {/* lower */}
          <div style={{ width: 258, height: 70, display: "flex", flexDirection: "row", marginTop: 8 }}>
            <div style={{
              width: 86, height: 62, background: "#E2D5B8", borderRadius: 4, borderWidth: 1, borderColor: "#9B8D75",
              display: "flex", flexDirection: "column"
            }}>
              <div style={{ width: 84, height: 12, display: "flex", flexDirection: "row", justifyContent: "space-between", paddingLeft: 4, paddingRight: 4, alignItems: "center" }}>
                <span style={{ fontSize: 4.5, fontWeight: 900, color: "#4A3D2C" }}>TAPE COUNTER</span>
                <span style={{ fontSize: 4.5, fontWeight: 800, color: "#8A7D68" }}>RESET ▣</span>
              </div>
              <div style={{ width: 76, height: 26, background: "#151515", borderRadius: 2, marginLeft: 4, display: "flex", alignItems: "center", justifyContent: "center" }}>
                <span style={{ fontSize: 17, color: "#F0E6C8", fontFamily: "Consolas, monospace", letterSpacing: 1 }}>{tapeNum}</span>
              </div>
              <canvas width={76} height={12} style={{ width: 76, height: 12, marginLeft: 4, marginTop: 4 }}
                draw={(ctx:any)=>{ ctx.bars(0,0,76,8,bands.slice(0,10).map(v=>v*1.1),{ fill:"#64533A", gap:1, radius:1 }); }}
              />
            </div>

            <div style={{ width: 152, height: 62, display: "flex", flexDirection: "column", marginLeft: 10 }}>
              <div style={{ width: 152, height: 32, display: "flex", flexDirection: "row", alignItems: "center", gap: 8 }}>
                <div style={{ width: 32, height: 32, borderRadius: 16, background: "#2A2A2A", display: "flex", alignItems: "center", justifyContent: "center" }} onClick={() => toggleMute()}>
                  <div style={{ width: 22, height: 22, borderRadius: 11, background: "#5A5A5A", display: "flex", alignItems: "center", justifyContent: "center" }}>
                    <div style={{ width: 2, height: 8, background: "#E6D8B8", borderRadius: 1 }} />
                  </div>
                </div>
                <div style={{ width: 1, height: 24, background: "rgba(0,0,0,0.10)" }} />
                <div style={{ width: 88, height: 24, display: "flex", flexDirection: "row", gap: 4, alignItems: "center" }}>
                  <div style={{ width: 22, height: 16, borderRadius: 2, background: "#FFF5E0", borderWidth: 1, borderColor: "#9E8E72", display: "flex", alignItems: "center", justifyContent: "center" }} onClick={() => prevTrack()}>
                    <span style={{ fontSize: 7, color: "#2A1E10", fontWeight: 700 }}>◂◂</span>
                  </div>
                  <div style={{ width: 26, height: 20, borderRadius: 2, background: "#FFF8E8", borderWidth: 1, borderColor: "#9A8C72", display: "flex", alignItems: "center", justifyContent: "center" }} onClick={() => playPause()}>
                    <span style={{ fontSize: 8, color: "#1E150E", fontWeight: 800 }}>{media&&media.status==="playing"?"❚❚":"▶"}</span>
                  </div>
                  <div style={{ width: 22, height: 16, borderRadius: 2, background: "#FFF5E0", borderWidth: 1, borderColor: "#9E8E72", display: "flex", alignItems: "center", justifyContent: "center" }} onClick={() => nextTrack()}>
                    <span style={{ fontSize: 7, color: "#2A1E10", fontWeight: 700 }}>▸▸</span>
                  </div>
                </div>
              </div>
              <canvas width={148} height={10} style={{ width: 148, height: 10, marginTop: 4 }}
                draw={(ctx:any)=>{
                  const vp=vol?vol.volume:42;
                  for(let i=0;i<26;i++){ const x=i*5.69, on=(i/25)*100<vp, h=i%5===0?8:i%2===0?5:3; ctx.rect(x,8-h,3,h,{ fill: !on?"rgba(0,0,0,0.16)":(i>21?"#D93A20":"#FF9A28") }); }
                }}
              />
              <span style={{ fontSize: 4, letterSpacing: 0.8, color: "rgba(0,0,0,0.34)", fontWeight: 800, marginTop: 2 }}>-30 -20 -10 -5 -3 -1 0 +1 +2 +3 dB</span>
            </div>
          </div>

          <div style={{ width: 258, height: 12, display: "flex", flexDirection: "row", paddingLeft: 4, marginTop: 2, alignItems: "center" }}>
            <div style={{ width: 6, height: 6, borderRadius: 3, background: "#7A7A7A", borderWidth: 1, borderColor: "#333" }} />
            <div style={{ flexGrow: 1, height: 1 }} />
            <div style={{ width: 6, height: 6, borderRadius: 3, background: "#7A7A7A", borderWidth: 1, borderColor: "#333" }} />
          </div>
        </div>

        {/* RIGHT */}
        <div style={{ width: 222, height: 226, display: "flex", flexDirection: "column", paddingRight: 22 }}>
          <div style={{
            width: 200, height: 200,
            background: "#1E1710", borderRadius: 6, borderWidth: 1, borderColor: "#0D0A08",
            display: "flex", flexDirection: "column", gap: 4, padding: 4
          }}>
            <div style={{ width: 190, height: 94, background: "#FAF1DC", borderRadius: 3, borderWidth: 1, borderColor: "#9A8B6E", overflow: "hidden", position: "relative" }}>
              <canvas width={190} height={94} style={{ width: 190, height: 94, position: "absolute", top: 0, left: 0 }}
                draw={(ctx: any) => {
                  const cx=95, cy=106, r=90;
                  const start=-62*Math.PI/180-Math.PI/2, end=62*Math.PI/180-Math.PI/2;
                  const dBs=[-20,-10,-7,-5,-3,-2,-1,0,1,2,3];
                  for(let i=0;i<dBs.length;i++){
                    const t=i/(dBs.length-1), ang=start+t*(end-start);
                    const r1=r-(dBs[i]>=0?(dBs[i]===0?16:11):7);
                    ctx.line(cx+Math.cos(ang)*r1,cy+Math.sin(ang)*r1,cx+Math.cos(ang)*(r-1),cy+Math.sin(ang)*(r-1),{ stroke: dBs[i]>0?"#BE1C1C":dBs[i]===0?"#000":"#2D2D2D", width: dBs[i]===0?1.6:dBs[i]>0?1.1:0.7 });
                    if(i%2===0||dBs[i]===0) ctx.text(cx+Math.cos(ang)*(r-20)-4,cy+Math.sin(ang)*(r-20)+2,String(dBs[i]),{ color: dBs[i]>0?"#A01414":"#222", size:6 });
                  }
                  for(let j=0;j<48;j++){ const t=j/47; if(j%4===0)continue; const a=start+t*(end-start); ctx.line(cx+Math.cos(a)*(r-4),cy+Math.sin(a)*(r-4),cx+Math.cos(a)*(r-1),cy+Math.sin(a)*(r-1),{ stroke:"rgba(0,0,0,0.24)", width:0.35 }); }
                  ctx.text(10,14,"VU",{ color:"#111", size:10 });
                  ctx.text(10,22,"LEFT",{ color:"rgba(0,0,0,0.35)", size:4 });
                  const lvl=typeof leftLevel!=='undefined'?leftLevel:0.44;
                  const n=Math.pow(lvl,0.58), ang=start+n*(end-start);
                  ctx.radialGlow(cx,cy,60,24,{ inner:"rgba(255,130,22,0.14)", outer:"rgba(0,0,0,0)" });
                  ctx.line(cx+Math.cos(ang+0.02)*10,cy+Math.sin(ang+0.02)*10,cx+Math.cos(ang)*(r-2),cy+Math.sin(ang)*(r-2),{ stroke:"rgba(0,0,0,0.18)", width:2.4 });
                  ctx.line(cx,cy,cx+Math.cos(ang)*(r-3),cy+Math.sin(ang)*(r-3),{ stroke:"#0B0B0B", width:1.35 });
                  if(n>0.82) ctx.line(cx+Math.cos(ang)*(r-18),cy+Math.sin(ang)*(r-18),cx+Math.cos(ang)*(r-3),cy+Math.sin(ang)*(r-3),{ stroke:"#C51E1E", width:1.35 });
                  ctx.circle(cx,cy,5.5,{ fill:"#222", stroke:"#666", strokeWidth:0.5 });
                  ctx.circle(cx,cy,1.8,{ fill:"#CCC" });
                  ctx.rect(0,0,190,22,{ fill:"rgba(255,255,230,0.28)" });
                }}
              />
            </div>
            <div style={{ width: 190, height: 94, background: "#FAF1DC", borderRadius: 3, borderWidth: 1, borderColor: "#9A8B6E", overflow: "hidden", position: "relative" }}>
              <canvas width={190} height={94} style={{ width: 190, height: 94, position: "absolute", top: 0, left: 0 }}
                draw={(ctx: any) => {
                  const cx=95, cy=106, r=90;
                  const start=-62*Math.PI/180-Math.PI/2, end=62*Math.PI/180-Math.PI/2;
                  const dBs=[-20,-10,-7,-5,-3,-2,-1,0,1,2,3];
                  for(let i=0;i<dBs.length;i++){
                    const t=i/(dBs.length-1), ang=start+t*(end-start);
                    const r1=r-(dBs[i]>=0?(dBs[i]===0?16:11):7);
                    ctx.line(cx+Math.cos(ang)*r1,cy+Math.sin(ang)*r1,cx+Math.cos(ang)*(r-1),cy+Math.sin(ang)*(r-1),{ stroke: dBs[i]>0?"#BE1C1C":dBs[i]===0?"#000":"#2D2D2D", width: dBs[i]===0?1.6:dBs[i]>0?1.1:0.7 });
                    if(i%2===0||dBs[i]===0) ctx.text(cx+Math.cos(ang)*(r-20)-4,cy+Math.sin(ang)*(r-20)+2,String(dBs[i]),{ color: dBs[i]>0?"#A01414":"#222", size:6 });
                  }
                  for(let j=0;j<48;j++){ const t=j/47; if(j%4===0)continue; const a=start+t*(end-start); ctx.line(cx+Math.cos(a)*(r-4),cy+Math.sin(a)*(r-4),cx+Math.cos(a)*(r-1),cy+Math.sin(a)*(r-1),{ stroke:"rgba(0,0,0,0.24)", width:0.35 }); }
                  ctx.text(10,14,"VU",{ color:"#111", size:10 });
                  ctx.text(10,22,"RIGHT",{ color:"rgba(0,0,0,0.35)", size:4 });
                  const lvl=typeof rightLevel!=='undefined'?rightLevel:0.40;
                  const n=Math.pow(lvl,0.58), ang=start+n*(end-start);
                  ctx.radialGlow(cx,cy,60,24,{ inner:"rgba(255,130,22,0.14)", outer:"rgba(0,0,0,0)" });
                  ctx.line(cx,cy,cx+Math.cos(ang)*(r-3),cy+Math.sin(ang)*(r-3),{ stroke:"#0B0B0B", width:1.35 });
                  if(n>0.82) ctx.line(cx+Math.cos(ang)*(r-18),cy+Math.sin(ang)*(r-18),cx+Math.cos(ang)*(r-3),cy+Math.sin(ang)*(r-3),{ stroke:"#C51E1E", width:1.35 });
                  ctx.circle(cx,cy,5.5,{ fill:"#222", stroke:"#666", strokeWidth:0.5 });
                  ctx.circle(cx,cy,1.8,{ fill:"#CCC" });
                  ctx.rect(0,0,190,22,{ fill:"rgba(255,255,230,0.28)" });
                }}
              />
            </div>
          </div>
          <div style={{ width: 200, height: 12, display: "flex", flexDirection: "row", justifyContent: "space-between", paddingLeft: 2, paddingRight: 2, marginTop: 4, alignItems: "center" }}>
            <div style={{ width: 62, height: 8, display: "flex", flexDirection: "row", gap: 4, alignItems: "center" }}>
              <span style={{ fontSize: 4.5, fontWeight: 800, color: "rgba(0,0,0,0.40)" }}>BIAS</span>
              <div style={{ width: 12, height: 4, borderRadius: 1, background: "#2A2A2A" }} />
              <span style={{ fontSize: 4.5, fontWeight: 800, color: "rgba(0,0,0,0.40)" }}>EQ</span>
            </div>
            <span style={{ fontSize: 4.5, fontWeight: 800, letterSpacing: 1, color: "rgba(0,0,0,0.30)" }}>MADE IN JAPAN 1976</span>
          </div>
        </div>
      </div>
    </div>
  );
}
