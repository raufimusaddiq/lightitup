// Aerie Isle — a tiny floating island for the desktop.
// Low-poly diorama: faceted grassland, pines, a warm cabin, a pond and a glowing
// waterfall spilling into the dusk sky. Dusk IBL, one cast-shadow sun, bloom, and
// a WGSL rock hook for strata + moss. CPU cores drive the little histogram.

const SKY = `
fn sky(d: vec3f) -> vec3f {
  let y = clamp(d.y * 0.5 + 0.5, 0.0, 1.0);
  let top = vec3f(0.010, 0.018, 0.058);
  let mid = vec3f(0.070, 0.085, 0.180);
  let hor = vec3f(0.32, 0.165, 0.215);
  let down = vec3f(0.032, 0.032, 0.065);
  var c = mix(down, hor, smoothstep(0.33, 0.48, y));
  c = mix(c, mid, smoothstep(0.48, 0.525, y));
  c = mix(c, top, smoothstep(0.52, 0.75, y));
  let sun = normalize(vec3f(-0.62, 0.12, 0.78));
  let s = max(dot(normalize(d), sun), 0.0);
  c += vec3f(1.0, 0.52, 0.24) * pow(s, 220.0) * 2.0;
  c += vec3f(1.0, 0.38, 0.18) * pow(s, 10.0) * 0.09;
  return c;
}
`;

const ROCK = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let warp = fbm3(s.world_pos * 1.6 + vec3f(0.0, s.time * 0.0, 3.1), 3);
  let band = sin(s.world_pos.y * 16.0 + warp * 2.2);
  let dark = srgb_to_linear(vec3f(0.185, 0.155, 0.215));
  let lite = srgb_to_linear(vec3f(0.370, 0.315, 0.405));
  o.albedo = mix(dark, lite, smoothstep(-0.5, 0.7, band));
  let up = smoothstep(0.45, 0.92, s.normal.y);
  let moss = smoothstep(0.30, 0.72, fbm3(s.world_pos * 3.4, 3) * 0.5 + 0.5);
  o.albedo = mix(o.albedo, srgb_to_linear(vec3f(0.145, 0.305, 0.175)), up * moss);
  o.roughness = 0.92;
  o.metalness = 0.0;
  return o;
}
`;

const GRASS = `
fn surface(s: SurfaceIn) -> Surface {
  var o = default_surface(s);
  let n = fbm3(s.world_pos * 3.8 + vec3f(4.0, 0.0, 1.0), 3) * 0.5 + 0.5;
  let t = smoothstep(0.40, 0.78, n);
  let low = srgb_to_linear(vec3f(0.22, 0.43, 0.25));
  let high = srgb_to_linear(vec3f(0.36, 0.60, 0.33));
  o.albedo = mix(low, high, t);
  let dry = smoothstep(0.64, 0.92, fbm3(s.world_pos * 2.1 + vec3f(9.0), 2) * 0.5 + 0.5);
  o.albedo = mix(o.albedo, srgb_to_linear(vec3f(0.44, 0.38, 0.19)), dry * 0.35);
  o.roughness = 0.9;
  o.metalness = 0.0;
  return o;
}
`;

const TREES: Array<[number, number, number, string, boolean]> = [
  [-0.62, -0.16, 1.08, "#2c6e4c", false],
  [-0.24, 0.36, 0.86, "#357a54", false],
  [0.04, -0.52, 0.94, "#2a6748", false],
  [0.84, -0.28, 0.72, "#3b8158", false],
  [-0.72, 0.42, 0.62, "#2f7050", false],
  [0.18, 0.62, 0.55, "#c9973f", true],
  [0.94, 0.22, 0.5, "#c98a3a", true],
];

const W = 440;
const H = 264;

export default function AerieIsle() {
  const time = useSource("system.time") as any || {};
  const cpu = useSource("system.cpu") as any || {};
  const mem = useSource("system.memory") as any || {};

  const ms = Number(time.unixMs || Date.now());
  const t = ms / 1000;
  const bob = Math.sin(t * 0.55) * 0.038;
  const cores: number[] = Array.isArray(cpu.cores) ? cpu.cores : [];
  const cpuPct = Math.round(Number(cpu.usage || 0));
  const memPct = Math.round(Number(mem.usagePercent || 0));
  const wind = Math.sin(t * 0.21) * 0.05;

  return (
    <div
      key="aerie-root"
      style={{
        width: W,
        height: H,
        position: "relative",
        borderRadius: 22,
        overflow: "hidden",
        background: "#090b14",
        boxShadow: "0 18px 44px rgba(0,0,0,0.45)",
      }}
    >
      <canvas3d
        key="aerie-stage"
        width={W}
        height={H}
        style={{ borderRadius: 22 }}
        draw={(ctx) => {
          ctx.clear(null);
          ctx.toneMapping("aces");
          ctx.exposure(1.1);
          ctx.bloom({ threshold: 0.85, strength: 0.42, radius: 0.55 });

          // Dusk sky: lighting + visible background.
          ctx.environment({ wgsl: SKY, intensity: 1.0, background: true });
          ctx.ambient("#4a5a86", 0.32);

          ctx.camera([2.45, 0.98 + bob * 0.4, 3.95], [0.05, -0.10, 0], { fov: 36 });

          // Sun + cool bounce from the clouds below.
          ctx.light("directional", {
            position: [-3.2, 3.6, 4.3],
            target: [0, 0, 0],
            color: "#ffd8b0",
            intensity: 3.1,
            castShadow: true,
            shadowMapSize: 1024,
            shadowRadius: 2.5,
            shadowBias: 0.0006,
          });
          ctx.light("hemisphere", {
            color: "#9dc0ff",
            groundColor: "#382a44",
            intensity: 1.0,
          });
          ctx.light("point", {
            position: [0.3, -1.5, 1.2],
            color: "#54d6f2",
            intensity: 8,
            distance: 4.5,
            decay: 2,
          });
          // warm spill from the cabin window
          ctx.light("point", {
            position: [1.16, 0.16, 0.62],
            color: "#ffb96a",
            intensity: 1.4,
            distance: 1.3,
            decay: 2,
          });
          // cool rim from behind separates the isle from the sky
          ctx.light("directional", {
            position: [2.6, 1.6, -3.4],
            target: [0.3, 0, 0],
            color: "#8fa8ff",
            intensity: 0.9,
          });

          // ---- floating island (bobs as one) ----
          ctx.group({ position: [0.5, bob, 0] }, () => {
            // underside rock, tip down
            ctx.cone({
              key: "island-rock",
              rotationDeg: [180, 0, 0],
              position: [0, -0.63, 0],
              scale: [2.34, 1.08, 2.34],
              segments: 11,
              material: { wgsl: ROCK, uniforms: [t, 0, 0, 0] },
              castShadow: true,
              receiveShadow: true,
            });
            // broken shards drifting under the island
            ctx.cone({
              position: [0.52, -1.02, 0.24],
              rotationDeg: [196, 24, 0],
              scale: [0.72, 0.52, 0.72],
              segments: 8,
              color: "#4b4356",
              roughness: 0.95,
              material: { wgsl: ROCK, uniforms: [t, 0, 0, 0] },
            });
            ctx.octahedron({
              position: [-0.82, -0.94, -0.18],
              rotationDeg: [22, t * 9, 12],
              scale: 0.2,
              color: "#55506a",
              roughness: 0.9,
            });
            ctx.octahedron({
              position: [1.02, -0.42, -0.42],
              rotationDeg: [12, -t * 7, 30],
              scale: 0.13,
              color: "#5a536e",
              roughness: 0.9,
            });

            // grassy shelf + dark rim
            ctx.cylinder({
              position: [0, -0.11, 0],
              scale: [2.44, 0.18, 2.44],
              segments: 12,
              color: "#2c2a30",
              roughness: 0.95,
              receiveShadow: true,
            });
            ctx.cylinder({
              position: [0, -0.055, 0],
              scale: [2.38, 0.15, 2.38],
              segments: 12,
              color: "#3f7a52",
              roughness: 0.88,
              receiveShadow: true,
            });
            ctx.cylinder({
              position: [0, -0.005, 0],
              scale: [2.26, 0.06, 2.26],
              segments: 12,
              material: { wgsl: GRASS, uniforms: [0, 0, 0, 0] },
              receiveShadow: true,
            });

            // pond
            ctx.cylinder({
              position: [-0.28, 0.014, 0.52],
              scale: [0.52, 0.012, 0.38],
              segments: 24,
              color: "#79d9e8",
              emissive: "#1d8fa6",
              emissiveIntensity: 0.35,
              metalness: 0.05,
              roughness: 0.08,
            });

            // pines
            for (const [x, z, sc, tone, autumn] of TREES) {
              ctx.cylinder({
                position: [x, 0.14 * sc, z],
                scale: [0.17 * sc, 0.3 * sc, 0.17 * sc],
                color: "#5a4232",
                roughness: 1,
                castShadow: true,
              });
              const layers: Array<[number, number, number]> = [
                [0.27, 0.5, 0.31],
                [0.48, 0.42, 0.235],
                [0.67, 0.32, 0.155],
              ];
              for (let i = 0; i < layers.length; i++) {
                const [ly, lh, lr] = layers[i];
                ctx.cone({
                  position: [x, (ly + i * 0.015) * sc, z],
                  scale: [lr * 2 * sc, lh * sc, lr * 2 * sc],
                  segments: 8,
                  color: tone,
                  roughness: 0.82,
                  emissive: autumn ? "#3a2408" : "#06140d",
                  emissiveIntensity: autumn ? 0.12 : 0.06,
                  castShadow: true,
                  receiveShadow: true,
                });
              }
            }

            // cabin
            ctx.box({
              position: [0.66, 0.115, 0.2],
              scale: [0.32, 0.23, 0.27],
              color: "#d9c6a4",
              roughness: 0.9,
              castShadow: true,
              receiveShadow: true,
            });
            ctx.cone({
              position: [0.66, 0.315, 0.2],
              scale: [0.42, 0.19, 0.37],
              segments: 8,
              rotationDeg: [0, 45, 0],
              color: "#8d4a33",
              roughness: 0.85,
              castShadow: true,
            });
            ctx.box({
              position: [0.66, 0.115, 0.342],
              scale: [0.085, 0.07, 0.012],
              color: "#ffd8a0",
              emissive: "#ffb35c",
              emissiveIntensity: 2.4,
              roughness: 0.5,
            });

            // stepping stones from the door toward the front lip
            for (let i = 0; i < 4; i++) {
              ctx.box({
                position: [0.62 - i * 0.065, 0.012 + i * 0.001, 0.4 + i * 0.105],
                rotationDeg: [0, 12 + i * 14, 0],
                scale: [0.115, 0.016, 0.085],
                color: "#bdb6a2",
                roughness: 0.92,
              });
            }

            // scattered stones
            ctx.icosphere({
              position: [-0.44, 0.045, -0.12],
              rotationDeg: [12, 30, 0],
              scale: [0.13, 0.085, 0.11],
              color: "#6b6477",
              roughness: 0.95,
            });
            ctx.icosphere({
              position: [0.14, 0.03, 0.16],
              rotationDeg: [40, 10, 0],
              scale: [0.065, 0.045, 0.06],
              color: "#6f6879",
              roughness: 0.95,
            });

            // glowing waterfall sheet off the front-right lip
            ctx.plane({
              position: [0.7, -0.62, 0.78],
              rotationDeg: [4, 26, 0],
              width: 0.26,
              height: 1.18,
              color: "#a9ecff",
              emissive: "#58c8e6",
              emissiveIntensity: 0.4,
              opacity: 0.2,
              side: "double",
              roughness: 0.25,
            });

            // waterfall droplets
            const drops: any[] = [];
            for (let i = 0; i < 36; i++) {
              const ph = (t * 0.42 + i * 0.117) % 1;
              drops.push({
                position: [
                  0.66 + Math.sin(i * 2.1) * 0.028 + ph * 0.07,
                  -ph * 1.36,
                  0.78 + Math.cos(i * 1.7) * 0.022 + ph * 0.03,
                ],
                scale: 0.018 + (i % 4) * 0.006,
                color: i % 3 === 0 ? "#eaffff" : "#9fe6ff",
              });
            }
            ctx.instances("sphere", drops, {
              emissive: "#7fdcff",
              emissiveIntensity: 1.5,
              roughness: 0.4,
            });

            // foam at the lip
            ctx.sphere({
              position: [0.68, 0.01, 0.76],
              scale: [0.2, 0.055, 0.1],
              color: "#dffaff",
              emissive: "#a8ecff",
              emissiveIntensity: 1.0,
              roughness: 0.6,
            });

            // fireflies around the isle
            const flies: any[] = [];
            for (let i = 0; i < 14; i++) {
              const a = t * (0.18 + (i % 3) * 0.05) + i * 1.31;
              const r = 1.35 + (i % 5) * 0.22;
              flies.push({
                position: [
                  Math.cos(a) * r,
                  -0.5 + Math.sin(t * 0.6 + i * 1.9) * 0.52,
                  Math.sin(a) * r,
                ],
                scale: 0.016 + (i % 3) * 0.007,
                color: i % 4 === 0 ? "#fff2c8" : "#ffcf8e",
              });
            }
            ctx.instances("sphere", flies, {
              emissive: "#ffc982",
              emissiveIntensity: 2.8,
              roughness: 0.5,
            });
          });

          // ---- clouds (outside the bob so the horizon stays calm) ----
          const cloud = (cx: number, cy: number, cz: number, s: number, drift: number) => {
            const x = cx + drift;
            const puffs: Array<[number, number, number, number, number]> = [
              [0, 0, 0, 1.0, 0.42],
              [0.44, -0.05, 0.06, 0.7, 0.34],
              [-0.46, -0.06, -0.04, 0.72, 0.32],
              [0.12, 0.16, -0.02, 0.62, 0.36],
            ];
            for (const [px, py, pz, pw, ph] of puffs) {
              ctx.sphere({
                position: [x + px * s, cy + py * s, cz + pz * s],
                scale: [pw * s, ph * s, pw * 0.72 * s],
                segments: 20,
                color: "#dfe7fb",
                roughness: 0.98,
                metalness: 0.0,
              });
            }
          };
          cloud(-1.35, 0.62, -1.9, 0.62, wind * 0.6);
          cloud(1.95, 0.35, -1.5, 0.5, -wind * 0.4);
          cloud(-0.5, -1.05, -1.2, 0.42, wind * 0.3);
          cloud(1.5, -1.3, -0.7, 0.32, -wind * 0.25);

          // a few far gulls
          ctx.instances("octahedron", [
            { position: [-1.1, 1.02, -2.2], rotationDeg: [0, 30, 70], scale: [0.10, 0.018, 0.018], color: "#20222e" },
            { position: [-0.82, 1.12, -2.3], rotationDeg: [0, 25, 70], scale: [0.08, 0.015, 0.015], color: "#20222e" },
            { position: [-0.55, 0.95, -2.2], rotationDeg: [0, 35, 70], scale: [0.07, 0.014, 0.014], color: "#20222e" },
          ], { roughness: 1 });
        }}
      />

      {/* legibility gradient */}
      <div
        style={{
          position: "absolute",
          left: 0,
          top: 100,
          width: W,
          height: H - 100,
          background: "linear-gradient(180deg, rgba(7,9,18,0.0), rgba(7,9,18,0.58))",
        }}
      />
      {/* hairline frame */}
      <div
        style={{
          position: "absolute",
          left: 0,
          top: 0,
          width: W,
          height: H,
          borderWidth: 1,
          borderColor: "rgba(255,255,255,0.14)",
          borderRadius: 22,
        }}
      />

      <div
        style={{
          position: "absolute",
          left: 15,
          bottom: 15,
          width: 176,
          display: "flex",
          flexDirection: "column",
          gap: 2,
          padding: [10, 12],
          borderRadius: 14,
          background: "rgba(9,13,23,0.62)",
          borderWidth: 1,
          borderColor: "rgba(150,220,255,0.18)",
          backdropBlur: "frosted",
          boxShadow: "0 10px 26px rgba(0,0,0,0.35)",
        }}
      >
        <span style={{ fontSize: 8, fontWeight: "bold", letterSpacing: 2.2, color: "#9be7ff" }}>
          AERIE ISLE
        </span>
        <span style={{ fontSize: 30, fontWeight: "semibold", color: "#f6ede2", fontVariant: "tabular-nums", lineHeight: 1.05 }}>
          {time.timeHms || "00:00:00"}
        </span>
        <span style={{ fontSize: 9, color: "rgba(246,237,226,0.55)", maxLines: 1 }}>
          {(time.dateDisplay as any) || "float · nowhere"}
        </span>
        <canvas
          key="aerie-cores"
          width={150}
          height={30}
          style={{ marginTop: 2 }}
          draw={(ctx) => {
            const vals = cores.length
              ? cores.map((c) => Math.min(1, Math.max(0.02, c / 100)))
              : Array.from({ length: 12 }, (_, i) => 0.18 + 0.14 * Math.sin(t * 0.9 + i * 0.7));
            ctx.bars(0, 1, 150, 11, vals, { fill: "#7fd8ee", gap: 2, radius: 2 });
            ctx.text(0, 25, `CPU ${cpuPct}%   MEM ${memPct}%`, {
              color: "rgba(246,237,226,0.62)",
              size: 9,
            });
          }}
        />
      </div>
    </div>
  );
}
