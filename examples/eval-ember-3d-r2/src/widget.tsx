// Ember Forge R2 v4 — final polish: volumetric pit, defined lumpy coals, fine spark dust, controlled bloom.

const COAL_SURFACE = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let t = s.params[0].x;
  let wp = s.world_pos;
  let p = wp * 3.2 + vec3f(t*0.12, t*0.05, -t*0.08);
  let n1 = fbm3(p, 4);
  let n2 = fbm3(p*2.0 + vec3f(2.4,0.7,1.1), 3);
  let crack = smoothstep(0.30, 0.80, n1);
  let vein  = smoothstep(0.20, 0.66, n2);
  let coal = srgb_to_linear(vec3f(0.105,0.082,0.072));
  let ash  = srgb_to_linear(vec3f(0.050,0.045,0.043));
  let base = mix(coal, ash, crack*0.55);
  let lavaA = srgb_to_linear(vec3f(0.96,0.36,0.08));
  let lavaB = srgb_to_linear(vec3f(0.97,0.68,0.28));
  let lava = mix(lavaA, lavaB, vein*0.5);
  o.albedo = mix(base, lava*0.24, (1.0-crack)*0.72);
  o.emissive = lava * (1.0-crack) * (0.38 + vein*0.34);
  let e=0.0024;
  var g=vec3f(fbm3(p+vec3f(e,0.0,0.0),2)-fbm3(p-vec3f(e,0.0,0.0),2), fbm3(p+vec3f(0.0,e,0.0),2)-fbm3(p-vec3f(0.0,e,0.0),2), fbm3(p+vec3f(0.0,0.0,e),2)-fbm3(p-vec3f(0.0,0.0,e),2))*(0.5/e);
  o.normal=normalize(s.normal + g*0.065);
  o.roughness = 0.84 - (1.0-crack)*0.12;
  o.metalness = 0.0;
  return o;
}
`;
const STONE_INNER = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let p = s.world_pos * 1.6;
  let n=fbm3(p,3); let r=fbm3(p*2.6,2);
  let b=srgb_to_linear(vec3f(0.30,0.26,0.23));
  let d=srgb_to_linear(vec3f(0.14,0.12,0.11));
  let soot = smoothstep(0.5,0.15, s.uv.y) * 0.38;
  o.albedo = mix(b,d, n*0.38 + r*0.18 + soot);
  o.emissive=vec3f(0.0);
  let e=0.003; var g=vec3f(fbm3(p+vec3f(e,0.0,0.0),2)-fbm3(p,2), fbm3(p+vec3f(0.0,e,0.0),2)-fbm3(p,2), fbm3(p+vec3f(0.0,0.0,e),2)-fbm3(p,2))/e;
  o.normal=normalize(s.normal+g*0.14);
  o.roughness=0.88; o.metalness=0.01;
  return o;
}
`;

export default function EmberForgeR2() {
  const time: any = useSource("system.time") as any || {};
  const cpu: any = useSource("system.cpu") as any || {};
  const mem: any = useSource("system.memory") as any || {};
  const [mode, setMode] = useState(0);

  const ms = Number(time.unixMs || Date.now());
  const sec = ms * 0.001;
  const tHms = (time.timeHms as string) || "00:00:00";
  const tDate = (time.dateDisplay as string) || "";
  const cpuU = Math.min(100, Math.max(0, Number(cpu.usage ?? 18)));
  const memU = Math.min(100, Math.max(0, Number(mem.usagePercent ?? 58)));
  const stoke = 0.52 + (cpuU / 100) * 0.55 + mode * 0.16;
  const rise = 0.42 + memU / 240;

  // coal chunks — 3 irregular scales rotated
  const chunks = [
    { pos:[0,-0.12,0.02] as any, scl:0.39+stoke*0.05, rot:[0.4, sec*0.18, 0.2] as any },
    { pos:[0.25,-0.09,0.13] as any, scl:0.22, rot:[0.3, sec*0.26+1.0, 0.6] as any },
    { pos:[-0.20,-0.10,-0.11] as any, scl:0.19, rot:[0.5, sec*0.15, sec*0.12] as any },
    { pos:[0.08,-0.06,-0.20] as any, scl:0.16, rot:[sec*0.10, 0.8, 0.3] as any },
  ];

  const embers: any[] = [];
  const EN = 10;
  for (let i=0;i<EN;i++){
    const base=(i/EN)*Math.PI*2;
    const ang=base + sec*(0.18 + i*0.012)*(i%2?1:-1);
    const rad=0.30 + Math.sin(i*1.7+sec*0.42)*0.06 + (i%3)*0.02;
    const y=-0.02 + Math.sin(i*2.1+sec*0.62)*0.12 + Math.cos(i+sec*0.3)*0.03;
    const sc=0.022 + (i%3)*0.003 + (stoke-0.5)*0.008;
    embers.push({ position:[Math.cos(ang)*rad, y, Math.sin(ang)*rad] as any, scale:Math.max(0.018,sc), rotation:[0, sec*0.9+i,0] as any, color: i%3===0?"#ff7a20":i%3===1?"#ff9e36":"#ffb94e" });
  }
  const sparks: any[] = [];
  const SN=20;
  for (let i=0;i<SN;i++){
    const tt=(sec*0.11*(0.8+rise*0.5)+i*0.471)%1.2;
    const y=-0.38+tt*1.58;
    const sp=tt*0.8+i*1.2;
    const r=(0.03+tt*0.30)*(0.6+Math.sin(i*1.1)*0.16);
    const x=Math.cos(sp)*r + Math.sin(i*2.0+sec*0.22)*0.022;
    const z=Math.sin(sp)*r + Math.cos(i*1.7+sec*0.20)*0.022;
    const s=0.007 + (1-tt*0.55)*0.007;
    sparks.push({ position:[x,y,z] as any, scale:s*(0.9+stoke*0.12), color: tt>0.75?"#ffe8bd":tt>0.4?"#ff8f32":"#ff5e22" });
  }

  const labels=["KINDLED","STOKED","WHITE-HOT"] as const;
  const lcols=["#e8a65a","#ff8c2a","#fff2c0"] as const;

  return (
    <div style={{ width:440, height:320, display:"flex", flexDirection:"row", gap:12, padding:12, borderRadius:22, background:"rgba(20,15,12,0.88)", borderWidth:1, borderColor:"rgba(255,148,52,0.22)", boxShadow:"0 20px 48px rgba(0,0,0,0.6), inset 0 1px 0 rgba(255,175,85,0.12)" }}>
      <canvas3d
        width={254}
        height={296}
        style={{ borderRadius:18, background:"radial-gradient(90% 66% at 50% 58%, rgba(70,40,22,0.78) 0%, rgba(18,12,10,0.98) 68%)", borderWidth:1, borderColor:"rgba(255,255,255,0.09)" }}
        draw={(ctx)=>{
          ctx.clear(null);
          ctx.bloom({ threshold:1.28, strength:0.26, radius:0.44 });
          ctx.toneMapping("aces");
          ctx.exposure(0.96);
          ctx.environment({ wgsl:"fn sky(d:vec3f)->vec3f { let y=clamp(d.y*0.5+0.5,0.0,1.0); let g=vec3f(0.04,0.028,0.021); let s=vec3f(0.12,0.078,0.054)*(0.18+y*0.62); return mix(g,s,pow(y,1.6))*0.94; }", intensity:1.05 });
          ctx.ambient("#3e2d22", 0.98);
          ctx.camera([0.42, 0.92, 2.08], [0, -0.04, 0], { fov:30 });
          ctx.light("point", { position:[0,-0.18,0.06], color:"#ff6e2a", intensity:9.5*stoke, distance:3.2, decay:2 });
          ctx.light("point", { position:[-0.88,0.86,0.95], color:"#ffbe7a", intensity:5.8, distance:3.8 });
          ctx.light("directional", { position:[1.8,2.2,0.9], target:[0,-0.08,0], color:"#ffe0bb", intensity:1.35 });

          // pit interior — inverted cylinder so interior lit
          ctx.group({ position:[0,-0.16,0] }, ()=>{
            ctx.cylinder({ scale:[1.46,0.52,1.46], position:[0,-0.18,0], side:"double", color:"#2d241e", roughness:0.84, metalness:0.04, material:{ wgsl:STONE_INNER }, segments:60 });
            // stone floor inside
            ctx.cylinder({ scale:[1.42,0.08,1.42], position:[0,-0.38,0], color:"#261e18", roughness:0.92, metalness:0.02, segments:40 });
            // rim
            ctx.torus({ position:[0,0.065,0], rotationDeg:[90,0,0], scale:[1.52,1.52,0.22], radius:0.35, tube:0.076, color:"#332821", metalness:0.58, roughness:0.48, segments:72 });
            ctx.torus({ position:[0,-0.03,0], rotationDeg:[90,0,0], scale:[1.24,1.24,0.12], radius:0.35, tube:0.022, color:"#402315", emissive:"#ff4510", emissiveIntensity:0.28*stoke, metalness:0.16, roughness:0.5, segments:56 });
          });

          // coals — distinct lumps
          for (const ch of chunks) {
            ctx.icosphere({ position:ch.pos, scale:ch.scl, rotation:ch.rot, segments:3, material:{ wgsl:COAL_SURFACE, uniforms:[sec*0.18, stoke, memU*0.01, 0] } });
          }

          ctx.instances("icosphere", embers, { emissive:"#ff7a20", emissiveIntensity:0.48*stoke, roughness:0.58, metalness:0.02, segments:1 });
          ctx.instances("sphere", sparks, { emissive:"#ff9f48", emissiveIntensity:0.62+stoke*0.10, roughness:1, metalness:0 });

          // outer plinth
          ctx.cylinder({ position:[0,-0.88,0], scale:[2.08,0.38,2.08], color:"#201a16", roughness:0.95, metalness:0.02, segments:36 });
        }}
      />

      <div style={{ display:"flex", flexDirection:"column", justifyContent:"space-between", width:150, height:296 }}>
        <div style={{ display:"flex", flexDirection:"column", gap:3 }}>
          <div style={{ display:"flex", flexDirection:"row", justifyContent:"space-between", alignItems:"center" }}>
            <span style={{ fontSize:8, fontWeight:"bold", letterSpacing:2.2, color:"#ff8a2a" }}>FORGE · R2</span>
            <div style={{ width:10, height:10, borderRadius:5, background:`rgba(255,110,28,${0.32+(cpuU/100)*0.5})`, boxShadow:`0 0 ${4+cpuU/20}px #ff6a21` }} />
          </div>
          <span style={{ fontSize:27, fontWeight:"semibold", color:"#fff4e8", lineHeight:1.0, fontVariant:"tabular-nums", textShadow:"0 1px 8px rgba(0,0,0,0.8)" }}>{tHms}</span>
          <span style={{ fontSize:9, color:"rgba(255,235,215,0.50)" }}>{tDate}</span>
        </div>

        <canvas width={150} height={108} draw={(c)=>{
          c.roundRect(0,0,150,108,12,{ fill:"rgba(255,255,255,0.045)" });
          c.roundRect(0,0,150,108,12,{ stroke:"rgba(255,255,255,0.07)", strokeWidth:1 });
          const v:number[]=[]; for(let i=0;i<12;i++) v.push(0.10+(cpuU/100)*(0.56-i*0.026)+Math.sin(sec*1.3+i*0.78)*0.06+mode*0.045);
          c.bars(10,14,130,20,v,{ fill:"#ff7e2a", gap:3, radius:3 });
          const h:number[]=[]; for(let i=0;i<18;i++) h.push(0.14+(memU/100)*0.48+Math.sin(sec*0.5+i*0.40)*0.10+(cpuU/100)*0.07*Math.sin(i*0.58));
          c.sparkline(10,42,130,22,h,{ stroke:"#ffb85a", fill:"rgba(255,150,60,0.11)", width:1.2 });
          c.text(10,76,`CPU ${Math.round(cpuU)}% · MEM ${Math.round(memU)}%`,{ color:"rgba(255,238,220,0.66)", size:9 });
          c.text(10,89,`stoke ×${stoke.toFixed(2)} ↑${rise.toFixed(2)}`,{ color:"rgba(255,200,150,0.50)", size:8.5 });
        }} />

        <div style={{ display:"flex", flexDirection:"column", gap:8 }}>
          <div style={{ display:"flex", flexDirection:"row", gap:6 }}>
            <div onClick={()=>setMode((m)=>(m+1)%3)} style={{ display:"flex", alignItems:"center", justifyContent:"center", padding:[5,11], borderRadius:11, background: mode===0?"rgba(255,135,38,0.14)":mode===1?"rgba(255,115,20,0.20)":"rgba(255,240,190,0.16)", borderWidth:1, borderColor: mode===0?"rgba(255,135,38,0.30)":mode===1?"rgba(255,105,20,0.44)":"rgba(255,240,190,0.40)", _hover:{ background:"rgba(255,135,38,0.26)" }, _active:{ opacity:0.7 } }}>
              <span style={{ fontSize:9, fontWeight:"bold", letterSpacing:1, color:(lcols as any)[mode] }}>{labels[mode]}</span>
            </div>
            <div style={{ display:"flex", flexDirection:"column", justifyContent:"center", padding:[2,8], borderRadius:10, background:"rgba(255,255,255,0.04)" }}>
              <span style={{ fontSize:7.5, color:"rgba(255,235,215,0.44)" }}>{EN} embers · {SN} sparks</span>
            </div>
          </div>
          <div style={{ display:"flex", flexDirection:"row", gap:6 }}>
            <div style={{ display:"flex", flexDirection:"column", padding:[6,8], borderRadius:10, background:"rgba(255,255,255,0.04)", flexGrow:1 }}>
              <span style={{ fontSize:7, letterSpacing:1, color:"rgba(255,240,220,0.36)" }}>FUEL</span>
              <span style={{ fontSize:11, fontWeight:"semibold", color:"#ffe0b8", fontVariant:"tabular-nums" }}>{Math.round(100-memU*0.30)}%</span>
            </div>
            <div style={{ display:"flex", flexDirection:"column", padding:[6,8], borderRadius:10, background:"rgba(255,255,255,0.04)", flexGrow:1 }}>
              <span style={{ fontSize:7, letterSpacing:1, color:"rgba(255,240,220,0.36)" }}>DRAFT</span>
              <span style={{ fontSize:11, fontWeight:"semibold", color:"#ffb070", fontVariant:"tabular-nums" }}>{(rise*1.5).toFixed(1)} m/s</span>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
