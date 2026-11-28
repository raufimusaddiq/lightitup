/**
 * SYNTH_STATUE v0.2 — synthwave Greek statue head modified.
 * Lofted marble bust, chrome visor, neon halos, glitch shards, synth grid.
 */
export default function SynthStatue(){
  const time=useSource("system.time") as any;
  const fft=useSource("audio.fft") as any;
  const t=Number(time?.unixMs || Date.now())/1000;
  const bands:number[] = fft?.bands || [];
  const bass=bands.length ? bands[0]*0.55+(bands[1]||0)*0.35+(bands[2]||0)*0.1 : 0;
  const mid=bands.length ? (bands[4]||0)*0.5+(bands[5]||0)*0.5 : 0;
  const hi=bands.length ? (bands[10]||0) : 0;

  function ring(cy:number,rx:number,rz:number,n:number,sx=1,ox=0,oz=0):[number,number,number][]{
    const p:[number,number,number][]=[];
    for(let i=0;i<n;i++){ const a=(i/n)*6.283185307; p.push([Math.cos(a)*rx*sx+ox, cy, Math.sin(a)*rz+oz]); }
    return p;
  }
  const N=32;
  const levels=[
    {y:-1.22,rx:0.68,rz:0.62,sx:1,ox:0,oz:0.02},{y:-0.92,rx:0.54,rz:0.51,sx:1,ox:0,oz:0.04},
    {y:-0.52,rx:0.78,rz:0.68,sx:0.98,ox:0,oz:0.02},{y:-0.18,rx:0.90,rz:0.76,sx:1,ox:0,oz:-0.02},
    {y:0.08,rx:0.95,rz:0.82,sx:1,ox:0,oz:-0.05},{y:0.32,rx:0.88,rz:0.80,sx:1.02,ox:0,oz:-0.08},
    {y:0.60,rx:0.86,rz:0.82,sx:1.06,ox:0,oz:-0.06},{y:0.88,rx:0.84,rz:0.80,sx:1,ox:0,oz:-0.03},
    {y:1.16,rx:0.79,rz:0.77,sx:1,ox:0,oz:0},{y:1.44,rx:0.58,rz:0.62,sx:1,ox:0,oz:0.03},{y:1.70,rx:0.16,rz:0.18,sx:1,ox:0,oz:0},
  ];
  const headRings=levels.map(L=>ring(L.y,L.rx,L.rz,N,L.sx,L.ox,L.oz));

  return (
    <div style={{ width:380, height:460, display:"flex", flexDirection:"column", position:"relative" }}>
      <canvas3d width={380} height={460} draw={(ctx)=>{
        const orbit=t*0.15;
        ctx.camera([Math.sin(orbit)*0.46,0.42,3.42],[0,0.18,0],{fov:33});
        ctx.environment({
          wgsl:`fn sky(dir: vec3f)->vec3f{
            let y=dir.y;
            let up=vec3f(0.03,0.02,0.16);
            let md=vec3f(0.20,0.05,0.30);
            let lo=vec3f(0.98,0.22,0.52);
            let du=vec3f(1.0,0.52,0.14);
            var col=mix(md,up,smoothstep(-0.2,0.28,y));
            col=mix(lo,col,smoothstep(-0.35,0.06,y)*0.88);
            let sd=normalize(vec3f(0.18,-0.16,-1.0));
            let sd2=dot(dir,sd);
            let sunC=pow(max(sd2,0.0),80.0)*3.0;
            let sunS=pow(max(sd2,0.0),18.0)*0.55;
            let sy=(dir.y+0.16)*18.0;
            let stripes=step(0.55,fract(sy*0.35));
            let gap=step(0.0,y+0.05)*step(y+0.22,0.18)*stripes*0.85;
            col+=vec3f(1.0,0.68,0.16)*(sunC+sunS)*(1.0-gap*0.7);
            col+=du*gap*0.55;
            if(hash33(dir*90.0).z>0.985 && y>0.20){col+=vec3f(0.9,0.95,1.0)*0.18;}
            col+=vec3f(1.0,0.18,0.60)*pow(max(1.0-abs(y+0.12)*3.8,0.0),2.2)*0.18;
            return col;
          }`, intensity:1.18,
        });
        ctx.light("directional",{position:[2.6,3.2,2.0],target:[0,0.2,0],intensity:3.1,color:"#ffe6c8"});
        ctx.light("directional",{position:[-2.4,1.3,-1.6],target:[0,0.2,0],intensity:1.72,color:"#8ae4ff"});
        ctx.light("point",{position:[0,0.15,-1.05],intensity:10.0+bass*20.0,color:"#ff3aa6",distance:6.0});
        ctx.ambient("#dcc8ff",0.30);
        ctx.exposure(1.08); ctx.toneMapping("neutral");
        ctx.bloom({threshold:1.06,strength:0.58+bass*0.42+mid*0.18,radius:0.60});
        ctx.clear(null);
        ctx.cylinder({position:[0,-1.18,0],radius:0.64,height:0.22,color:"#0f0a18",metalness:0.12,roughness:0.68});

        const sx=Math.sin(t*0.7)*0.012+bass*0.03;
        const sy=bass*0.04;
        ctx.group({position:[sx,sy,0], rotation:[0, Math.sin(t*0.20)*0.10+bass*0.06, Math.sin(t*0.31)*0.012]}, ()=>{
          ctx.loft(headRings,{
            key:"bust", color:"#e7ddd2", metalness:0.02, roughness:0.44,
            wgsl:`fn surface(s:SurfaceIn)->Surface{
              var o=default_surface(s);
              let wp=s.world_pos*1.45;
              let n1=fbm3(wp*0.85,3);
              let n2=fbm3(wp*1.9+vec3f(2.3,0.7,1.1),2);
              let vein=smoothstep(0.18,0.0,abs(n1*0.56))*0.85;
              let mar=mix(vec3f(0.93,0.88,0.81),vec3f(0.87,0.85,0.80),clamp(n1*0.5+0.5,0.0,1.0));
              var alb=mar*(0.98+vein*0.10)+vec3f(0.07,0.06,0.05)*n2*0.06;
              let vc=voronoi3(wp*2.8+vec3f(0.3,1.2,0.4));
              let crack=(1.0-smoothstep(0.02,0.095,vc.x))*0.18;
              let ao=clamp((s.world_pos.y+1.35)*0.55,0.22,1.0);
              let under=pow(max(-s.normal.y,0.0),1.8)*vec3f(1.0,0.20,0.58)*0.20;
              let side=pow(max(dot(s.normal,vec3f(0.0,0.0,1.0)),0.0),1.5)*vec3f(1.0,0.18,0.6)*0.08;
              o.albedo=alb*ao+under+side;
              o.roughness=clamp(0.42-vein*0.11+crack*0.16,0.18,0.95);
              if(s.world_pos.y>0.78){o.roughness*=0.80;}
              o.ao=ao*(1.0-crack*0.4);
              return o;
            }`,
            uniforms:[t,bass*2.0,hi,0],
          });
          ctx.box({position:[0,0.40,0.79],scale:[1.72,0.042,0.38],rotation:[0.05,0,0],color:"#d8f6ff",metalness:0.96,roughness:0.14,emissive:"#ff3ab0",emissiveIntensity:0.18+bass*0.55+hi*0.25,key:"visor"});
          ctx.box({position:[0,0.36,0.81],scale:[1.68,0.008,0.32],color:"#ffffff",emissive:"#29e8ff",emissiveIntensity:1.2+bass*1.0,metalness:0,roughness:0.2});
          ctx.extrude([[0,0],[0.12,0.04],[0.18,0.18],[0.10,0.28],[-0.04,0.20],[-0.08,0.08]],0.02,{
            position:[-0.48,0.14,0.70],rotationDeg:[4,18,-12],scale:[0.60,0.60,1],color:"#ffffff",emissive:"#ff3ac3",emissiveIntensity:0.9+bass*1.6,metalness:0.15,roughness:0.35,
          });
          ctx.extrude([[0,0],[0.10,0.02],[0.14,0.12],[0.05,0.18],[-0.06,0.10]],0.015,{
            position:[0.52,0.20,0.56],rotationDeg:[8,-22,8],scale:[0.50,0.50,1],color:"#ffffff",emissive:"#29e8ff",emissiveIntensity:0.7+mid*1.2,metalness:0.1,roughness:0.4,
          });
          ctx.torus({position:[0,0.20,-0.01],rotationDeg:[80,6,0],radius:1.12,tube:0.020,color:"#ffffff",emissive:"#29e8ff",emissiveIntensity:1.9+bass*1.2,metalness:0,roughness:0.25});
          ctx.torus({position:[0,0.12,0.05],rotationDeg:[80,92,14],radius:1.29,tube:0.013,color:"#ffffff",emissive:"#ff3ac3",emissiveIntensity:1.25+mid*1.4+bass*0.7,metalness:0,roughness:0.3,opacity:0.9});
          const pA=t*0.9;
          ctx.sphere({position:[Math.cos(pA)*1.18,0.62+Math.sin(pA*1.4)*0.22,Math.sin(pA)*1.18],radius:0.022,color:"#ffffff",emissive:"#29e8ff",emissiveIntensity:2.2});
          const pB=t*0.65+2.1;
          ctx.sphere({position:[Math.cos(pB)*1.05,0.15+Math.sin(pB*1.1)*0.18,Math.sin(pB)*1.05],radius:0.018,color:"#ffffff",emissive:"#ff3ac3",emissiveIntensity:2.0});
        });

        ctx.shader(`let uv=in.uv;
          if(uv.y<0.545){
            let gy=(0.545-uv.y)/0.545;
            let depth=0.018/max(gy,0.0006);
            let lx=fract((uv.x-0.5)*depth*20.0);
            let lz=fract(depth*6.2 - u.resolution_time.z*0.92);
            let gx=step(0.935,lx);
            let gz=step(0.95,lz);
            let fade=pow(1.0-gy,2.15);
            let glow=pow(max(1.0-gy*1.25,0.0),3.2);
            var col=vec3f(0.02,0.02,0.07)+vec3f(0.08,0.84,1.0)*(gx+gz)*fade*1.15+vec3f(1.0,0.18,0.58)*glow*0.13;
            let hl=exp(-pow((uv.y-0.545)*74.0,2.0))*0.88;
            col+=vec3f(1.0,0.42,0.72)*hl;
            let vig=1.0-pow(abs(uv.x-0.5)*1.5,2.2)*0.6;
            return vec4f(col*vig,0.9*(1.0-smoothstep(0.58,0.08,uv.y)));
          } else { return vec4f(0.0); }
        `,{time:t, uniforms:[bass,mid,0,0]});

        // audio pedestal bars (use JS bands)
        for(let i=0;i<7;i++){
          const bn=(bands[i]||0)*1.8+0.08;
          const x=(i-3)*0.14;
          ctx.box({
            position:[x, -0.93+bn*0.28, -0.30],
            scale:[0.052, 0.06+bn*0.54, 0.052],
            color:"#ffffff",
            emissive: i%2===0 ? "#29e8ff" : "#ff3ac3",
            emissiveIntensity: 0.9+bn*2.0,
            roughness:0.4,
          });
        }
      }}/>

      <div style={{ position:"absolute", top:12, left:15, display:"flex", flexDirection:"column", gap:2 }}>
        <span style={{ color:"#eaf6ff", fontSize:10, fontWeight:700, letterSpacing:2.4, textShadow:"0 1px 6px rgba(0,0,0,0.9), 0 0 14px rgba(64,220,255,0.75)"}}>SYNTH_STATUE // v02</span>
        <span style={{ color:"#86e9ff", fontSize:8.5, letterSpacing:1.6, textShadow:"0 1px 4px rgba(0,0,0,0.9)"}}>▞ MARBLE + CHROME — MODIFIED</span>
      </div>
      <div style={{ position:"absolute", bottom:14, left:15, right:15, display:"flex", flexDirection:"row", justifyContent:"space-between", alignItems:"flex-end" }}>
        <div style={{ display:"flex", flexDirection:"column", gap:2 }}>
          <span style={{ color:"#ffffff", fontSize:30, fontWeight:700, letterSpacing:-0.8, lineHeight:1.0, textShadow:"0 1px 10px rgba(0,0,0,0.95), 0 0 22px rgba(255,48,158,0.6)"}}>{time?.timeHm ?? "--:--"}</span>
          <span style={{ color:"#ffc3e8", fontSize:10, letterSpacing:1.2, textShadow:"0 1px 4px rgba(0,0,0,0.85)"}}>{time?.dateDisplay ?? ""} · {time?.weekdayShort ?? ""}</span>
          <div style={{ width:92, height:2, background:"linear-gradient(90deg,#29e8ff,#ff3ac3)", opacity:0.95, marginTop:3, borderRadius:1 }} />
        </div>
        <div style={{ display:"flex", flexDirection:"column", alignItems:"flex-end", gap:3 }}>
          <div style={{ display:"flex", flexDirection:"row", gap:6, alignItems:"center" }}>
            <div style={{ width:36, height:2, background:"#29e8ff", borderRadius:1, opacity:0.55 + bass*0.45 }} />
            <span style={{ color:"#7fe9ff", fontSize:8, letterSpacing:1.8, textShadow:"0 0 8px rgba(80,220,255,0.95)"}}>AUDIO {fft?.rms ? Math.round(fft.rms*100) : 0}%</span>
          </div>
          <span style={{ color:"rgba(255,255,255,0.58)", fontSize:8, letterSpacing:1.0, textShadow:"0 1px 3px rgba(0,0,0,0.8)"}}>Duke 017 · visor 80s</span>
        </div>
      </div>
    </div>
  );
}
