// LightItUp Native Widget SDK Type Definitions (v0.2.0)

export type SourceTopic =
  | "system.time"
  | "system.cpu"
  | "system.memory"
  | "system.disk"
  | "system.network"
  | "system.battery"
  | "system.gpu"
  | "audio.volume"
  | "audio.fft"
  | "display.brightness"
  | "media.now_playing"
  | "os.window"
  | "os.recycle_bin"
  | "os.wifi"
  | "os.bluetooth"
  | (string & {});

export interface TimeSourceData {
  iso: string;
  unixMs: number;
  hour: string;
  minute: string;
  second: string;
  weekday: string;
  weekdayShort: string;
  /** Formatted short date, e.g. "Sat · Nov 28". */
  dateDisplay: string;
  timeHm: string;
  timeHms: string;
}

export interface CpuSourceData {
  usage: number;
  coreCount: number;
  cores: number[];
  brand: string;
}

export interface MemorySourceData {
  usedBytes: number;
  totalBytes: number;
  usagePercent: number;
  usedGb: number;
  totalGb: number;
}

export interface GpuSourceData {
  name: string;
  vendorId: number;
  deviceId: number;
  dedicatedVramMb: number;
  vramUsedMb: number;
  vramBudgetMb: number;
  vramPercent: number;
}

export interface DiskSourceData {
  disks: Array<{ name: string; mount: string; totalGb: number; availableGb: number; usedPercent: number }>;
}

export interface NetworkSourceData {
  totalRxBytes: number;
  totalTxBytes: number;
  rxBytesPerSec?: number;
  txBytesPerSec?: number;
  interfaces: Array<{ name: unknown; rxBytes: number; txBytes: number; totalRxBytes: number; totalTxBytes: number }>;
}

export interface BatterySourceData {
  present: boolean;
  percent: number;
  charging: boolean;
  acOnline: boolean;
}

export interface AudioVolumeData {
  volume: number;
  scalar: number;
  muted: boolean;
}

export interface AudioFftData {
  /** 16 normalized frequency bands in [0, 1] from WASAPI loopback. */
  bands: number[];
  peak: number;
  rms: number;
}

export interface DisplayBrightnessData {
  percent: number;
  current: number;
  min: number;
  max: number;
}

export interface MediaNowPlayingData {
  active: boolean;
  status: "playing" | "paused" | "stopped" | "changing" | "opened" | "closed";
  title: string;
  artist: string;
  album: string;
  thumbnail?: string;
}

export interface OsWindowData {
  title: string;
  processName: string;
  pid: number;
}

export interface OsRecycleBinData {
  empty: boolean;
  itemCount: number;
  sizeBytes: number;
}

export interface OsWifiData {
  connected: boolean;
  ssid: string;
  signalPercent: number;
}

export interface OsBluetoothData {
  available: boolean;
  deviceCount: number;
  connectedCount: number;
}

export interface StyleProps {
  display?: "flex" | "grid" | "none";
  flexDirection?: "row" | "column";
  flexWrap?: "nowrap" | "wrap";
  alignItems?: "flex-start" | "center" | "flex-end" | "stretch";
  alignSelf?: "flex-start" | "center" | "flex-end" | "stretch";
  justifyContent?: "flex-start" | "center" | "flex-end" | "space-between" | "space-around" | "space-evenly";
  gap?: number;
  rowGap?: number;
  columnGap?: number;
  padding?: number | string | [number, number] | [number, number, number, number];
  paddingTop?: number;
  paddingRight?: number;
  paddingBottom?: number;
  paddingLeft?: number;
  margin?: number | string | [number, number] | [number, number, number, number];
  width?: number | string;
  height?: number | string;
  minWidth?: number | string;
  maxWidth?: number | string;
  minHeight?: number | string;
  maxHeight?: number | string;
  flexGrow?: number;
  flexShrink?: number;
  gridTemplateColumns?: string;
  position?: "relative" | "absolute";
  top?: number;
  right?: number;
  bottom?: number;
  left?: number;
  background?: string;
  color?: string;
  fontFamily?: string;
  fontSize?: number;
  fontWeight?: number | "thin" | "light" | "normal" | "medium" | "semibold" | "bold";
  letterSpacing?: number;
  lineHeight?: number;
  textAlign?: "left" | "center" | "right";
  maxLines?: number;
  fontVariant?: "normal" | "tabular-nums";
  borderRadius?: number;
  borderWidth?: number;
  borderColor?: string;
  boxShadow?: string;
  /** Native Direct2D text drop shadow (e.g. "0 1px 3px rgba(0,0,0,0.82)") for legibility on transparent wallpapers or over <canvas3d>. */
  textShadow?: string;
  opacity?: number;
  /** Blurs the Windows desktop behind the widget window (HostBackdropBrush), not sibling <canvas3d> nodes inside the same widget. */
  backdropBlur?: "none" | "acrylic" | "mica" | "frosted";
  overflow?: "visible" | "hidden";
  _hover?: Partial<StyleProps>;
  _active?: Partial<StyleProps>;
  transition?: Record<string, unknown>;
}

export type BuiltinActionOp =
  | "audio.set_volume"
  | "audio.adjust_volume"
  | "audio.toggle_mute"
  | "display.set_brightness"
  | "display.adjust_brightness"
  | "media.play_pause"
  | "media.next"
  | "media.prev"
  | "os.wifi_toggle"
  | "os.wifi_set"
  | "os.bluetooth_toggle"
  | "os.bluetooth_set"
  | "os.clipboard_set"
  | "os.launch"
  | "os.empty_recycle_bin"
  | "os.lock";

/** Exact `args` object expected when invoking `useAction(id)(args)` for each built-in `[[actions]]` op. */
export interface BuiltinActionArgs {
  "audio.set_volume": { volume: number }; // 0..100
  "audio.adjust_volume": { delta?: number }; // default 5 (e.g. 5 or -5)
  "audio.toggle_mute": Record<string, never>;
  "display.set_brightness": { percent: number }; // 0..100 integer
  "display.adjust_brightness": { delta?: number }; // default 10 (e.g. 10 or -10)
  "media.play_pause": Record<string, never>;
  "media.next": Record<string, never>;
  "media.prev": Record<string, never>;
  "os.wifi_toggle": Record<string, never>;
  "os.wifi_set": { enabled: boolean };
  "os.bluetooth_toggle": Record<string, never>;
  "os.bluetooth_set": { enabled: boolean };
  "os.clipboard_set": { text: string };
  "os.launch": { target: string }; // URL, executable, ms-settings:*, shell:RecycleBinFolder
  "os.empty_recycle_bin": Record<string, never>;
  "os.lock": Record<string, never>;
}

export interface CanvasContext2D {
  rect(x: number, y: number, w: number, h: number, opts?: { fill?: string; stroke?: string; strokeWidth?: number }): void;
  roundRect(x: number, y: number, w: number, h: number, radius: number, opts?: { fill?: string; stroke?: string; strokeWidth?: number }): void;
  line(x1: number, y1: number, x2: number, y2: number, opts: { stroke: string; width?: number }): void;
  circle(cx: number, cy: number, r: number, opts?: { fill?: string; stroke?: string; strokeWidth?: number }): void;
  arc(cx: number, cy: number, r: number, startRad: number, endRad: number, opts: { stroke: string; width?: number; cap?: "butt" | "round" }): void;
  bars(x: number, y: number, w: number, h: number, values: number[], opts: { fill: string; gap?: number; radius?: number }): void;
  text(x: number, y: number, text: string, opts: { color: string; size?: number }): void;
  sparkline(x: number, y: number, w: number, h: number, values: number[], opts: { stroke: string; fill?: string; width?: number; dot?: string }): void;
  radialGlow(cx: number, cy: number, rx: number, ry: number, opts?: { inner?: string; outer?: string }): void;
}

// ---------------------------------------------------------------------------------------------
// 3D (native wgpu DX12). Units: world units ("meters-ish"); +Y up, right-handed, camera looks
// from `position` toward `target`. Every primitive fits a 1×1×1 box centered at the origin.
// Names and semantics follow three.js r155+ (MeshStandardMaterial, physical light units).
// Nothing is lit unless you add a light, an environment, ambient, or emissive. No hidden defaults.
// ---------------------------------------------------------------------------------------------

export type Vec3 = [number, number, number];

/** Unit-sized primitives. Size params override: box(width,height,depth)=1, sphere/icosphere radius .5,
 *  torus radius .35 + tube .15, cylinder/cone radius .5 height 1, plane 1×1 (XY, faces +Z), ring inner .25 outer .5. */
export type Primitive3D = "box" | "cube" | "sphere" | "icosphere" | "torus" | "cylinder" | "cone" | "octahedron" | "plane" | "ring";

export interface Transform3D {
  /** World position. Default [0,0,0]. */
  position?: Vec3;
  /** Euler XYZ rotation in RADIANS (three.js). */
  rotation?: Vec3;
  /** Euler XYZ rotation in degrees (alternative to `rotation`). */
  rotationDeg?: Vec3;
  /** Uniform number or per-axis [x,y,z]. Default 1. */
  scale?: number | Vec3;
}

export interface Material3D {
  /** Base color (sRGB CSS color). Default "#ffffff". Multiplies `map`. */
  color?: string;
  /** 0 = dielectric, 1 = metal. Default 0. Metals need an environment or lights to show reflections. */
  metalness?: number;
  /** 0 = mirror, 1 = fully matte. Default 1. */
  roughness?: number;
  /** Self-illumination color (sRGB). Not affected by lights. */
  emissive?: string;
  /** Multiplier for `emissive` (HDR; > 1 glows with bloom). Default 1. */
  emissiveIntensity?: number;
  /** 0–1. Values < 1 make the mesh transparent automatically. Default 1. */
  opacity?: number;
  transparent?: boolean;
  /** Which faces render. Default "front". Use "double" for open/thin shapes, "back" for rooms. */
  side?: "front" | "back" | "double";
  wireframe?: boolean;
  /** Texture URIs: "asset://path/under/assets.png" or "data:image/png;base64,...". PNG/JPG. */
  map?: string;
  /** Tangent-space normal map (linear). */
  normalMap?: string;
  /** Default 1. Scales normal-map strength. */
  normalScale?: number;
  /** Roughness from the G channel (glTF/three.js convention). */
  roughnessMap?: string;
  /** Metalness from the B channel. */
  metalnessMap?: string;
  emissiveMap?: string;
  /** Ambient occlusion from the R channel. */
  aoMap?: string;
  /** WGSL surface hook: `fn surface(s: SurfaceIn) -> Surface { var o = default_surface(s); ... return o; }`.
   *  `SurfaceIn` provides `{ world_pos, local_pos, normal, tangent, uv, view_dir, time, params }`.
   *  `Surface` fields: `{ albedo: vec3f, alpha: f32, normal: vec3f, roughness: f32, metalness: f32, emissive: vec3f, ao: f32 }`.
   *  Set `transparent: true` on the mesh if your hook outputs `o.alpha < 1.0`.
   *  Note: there is NO `emissiveIntensity` field inside WGSL `Surface` — multiply `o.emissive` directly for HDR bloom (> 1.0).
   *  Compile errors return as diagnostics with YOUR line numbers; the mesh renders magenta until fixed. */
  wgsl?: string;
  /** Up to 16 floats readable in the hook as s.params[0].x … s.params[3].w. */
  uniforms?: number[];
}

export interface Mesh3dSpec extends Transform3D, Material3D {
  /** Name used by camera.fit and in diagnostics ("mesh:<key>"). */
  key?: string;
  primitive?: Primitive3D;
  /** Material props may also be grouped here; they are merged onto the mesh. */
  material?: Material3D;
  /** Curve segments (cylinder/cone/torus/ring 3..=256, sphere 4..=256; defaults: sphere/cylinder/cone 48, torus/ring 64; icosphere subdivisions 0..=5, default 3). */
  segments?: number;
  /** Outer radius (sphere/cylinder/cone/torus/ring). */
  radius?: number;
  /** Alias for `radius` (handy on `ring`). */
  outerRadius?: number;
  height?: number;
  width?: number;
  depth?: number;
  /** Torus tube radius. */
  tube?: number;
  /** Ring inner radius. */
  innerRadius?: number;
  /** glTF animation clip name (or numeric index string). */
  animation?: string;
  /** Explicit glTF animation time in seconds (defaults to Scene3d.time when animation is set). */
  animationTime?: number;
  /** Playback speed multiplier for glTF animations (default 1.0). */
  animationSpeed?: number;
  /** Loop glTF animation clip when exceeding duration (default true). */
  animationLoop?: boolean;
  /** Morph target weights overriding glTF defaults. */
  morphWeights?: number[];
  /** Per-mesh 3D raycast click handler (receives PickHit3D + click coordinates). */
  onClick?: (ev: PickHit3D & { x: number; y: number; key?: string }) => void;
  /** Per-mesh 3D raycast hover handler (`hit` is null on leave). */
  onHover?: (ev: { hit: PickHit3D | null; x: number; y: number; key?: string }) => void;
  /** Default false (three.js). Needs a light with castShadow. */
  castShadow?: boolean;
  /** Default false (three.js). */
  receiveShadow?: boolean;
}

export interface Frame3D {
  /** Elapsed widget animation seconds. */
  time: number;
  /** Step delta seconds (~0.0167 at 60fps). */
  dt: number;
  /** Monotonic 0-based frame counter. */
  index: number;
}

export interface PickHit3D {
  key?: string;
  meshIndex: number;
  instanceIndex?: number;
  distance: number;
  point: Vec3;
  normal: Vec3;
}

export interface Light3dSpec {
  /** "directional" (sun, lux), "point"/"spot" (candela, inverse-square falloff), "hemisphere", "ambient".
   *  Typical: directional 1–5, point/spot 5–50 at a few units away, ambient/hemisphere 0.2–1. */
  kind?: "directional" | "point" | "spot" | "hemisphere" | "ambient";
  position?: Vec3;
  /** Directional/spot lights shine from `position` toward `target`. Default [0,0,0]. */
  target?: Vec3;
  color?: string;
  intensity?: number;
  /** Point/spot cutoff distance; 0 = infinite. */
  distance?: number;
  /** Default 2 (physical). */
  decay?: number;
  /** Spot cone half-angle in RADIANS (three.js). Or use angleDeg. Default 60°. */
  angle?: number;
  angleDeg?: number;
  /** 0–1 soft spot edge. */
  penumbra?: number;
  /** Hemisphere light bottom color (top is `color`). */
  groundColor?: string;
  /** Directional/spot only; at most 2 casting lights. */
  castShadow?: boolean;
  shadowBias?: number;
  shadowNormalBias?: number;
  /** Soft shadow blur in texels. Default 1. */
  shadowRadius?: number;
  /** 256–4096. Default 2048. */
  shadowMapSize?: number;
}

export interface Camera3dSpec {
  position?: Vec3;
  target?: Vec3;
  up?: Vec3;
  /** Vertical field of view in degrees. Default 50. */
  fov?: number;
  near?: number;
  far?: number;
  type?: "perspective" | "orthographic";
  /** Visible world height for orthographic cameras. Default 2. */
  orthoHeight?: number;
  /** Keep the viewing direction, move the camera so these mesh keys (or everything) fill the view. */
  fit?: true | { targets?: string[]; padding?: number };
}

export interface Environment3dSpec {
  /** Equirectangular image: "asset://studio.hdr" (.hdr/.png/.jpg). */
  map?: string;
  /** Or a procedural sky: `fn sky(dir: vec3f) -> vec3f` returning linear HDR radiance. */
  wgsl?: string;
  /** Lighting/background multiplier. Default 1. */
  intensity?: number;
  /** Also draw the environment behind the scene (opaque). Default false = transparent desktop. */
  background?: boolean;
  /** Y rotation in radians (or rotationDeg). */
  rotation?: number;
  rotationDeg?: number;
}

export interface Instance3D extends Transform3D {
  /** Per-instance tint (multiplies the material color). */
  color?: string;
}

export interface Geometry3D {
  /** xyz triples. */
  positions: number[] | Float32Array;
  /** Optional; computed (smooth) when omitted. */
  normals?: number[] | Float32Array;
  /** Optional uv pairs (0,0 = top-left of a texture). */
  uvs?: number[] | Float32Array;
  /** Optional triangle indices (counter-clockwise = front face). */
  indices?: number[] | Uint32Array;
}

export interface Scene3dSpec {
  /** Enable 60fps 3D animation loop for this scene (uniform `time` fast path if draw takes 1 arg, or JS re-eval if `draw(ctx, frame)`). */
  animate?: boolean;
  /** Optional FPS cap (1..=60). Defaults to 60. */
  fps?: number;
  /** Explicit shader/animation timestamp in seconds. */
  time?: number;
  /** Built-in left-drag yaw/pitch orbit and scroll-wheel zoom around camera.target. */
  orbit?: boolean;
  /** null = transparent desktop behind the scene. */
  clearColor?: string | null;
  ambientColor?: string;
  /** Default 0. */
  ambientIntensity?: number;
  camera?: Camera3dSpec;
  lights?: Light3dSpec[];
  meshes?: Mesh3dSpec[];
  environment?: Environment3dSpec;
  /** Default "neutral" (keeps authored colors faithful). */
  toneMapping?: "none" | "neutral" | "aces" | "agx" | "reinhard";
  /** Default 1. */
  exposure?: number;
  /** Off unless set. Defaults: threshold 1, strength 0.5, radius 0.5. */
  bloom?: { threshold?: number; strength?: number; radius?: number };
  /** three.js fog: `density` (exp²) or `near`/`far` (linear). */
  fog?: { color?: string; density?: number; near?: number; far?: number };
}

export interface CanvasContext3D {
  /** Set the camera FIRST if you use pixelToWorld/worldPerPixel. */
  camera(position: Vec3, target?: Vec3, opts?: Omit<Camera3dSpec, "position" | "target">): void;
  light(kind: NonNullable<Light3dSpec["kind"]>, opts?: Omit<Light3dSpec, "kind">): void;
  /** Legacy form: light(position, { kind, ... }). */
  light(position: Vec3, opts?: Light3dSpec): void;
  ambient(color?: string, intensity?: number): void;
  clear(color: string | null): void;
  mesh(primitive: Primitive3D, opts?: Omit<Mesh3dSpec, "primitive">): void;
  box(opts?: Omit<Mesh3dSpec, "primitive">): void;
  cube(opts?: Omit<Mesh3dSpec, "primitive">): void;
  sphere(opts?: Omit<Mesh3dSpec, "primitive">): void;
  icosphere(opts?: Omit<Mesh3dSpec, "primitive">): void;
  torus(opts?: Omit<Mesh3dSpec, "primitive">): void;
  cylinder(opts?: Omit<Mesh3dSpec, "primitive">): void;
  cone(opts?: Omit<Mesh3dSpec, "primitive">): void;
  octahedron(opts?: Omit<Mesh3dSpec, "primitive">): void;
  plane(opts?: Omit<Mesh3dSpec, "primitive">): void;
  ring(opts?: Omit<Mesh3dSpec, "primitive">): void;
  /** Custom triangle mesh. Omit `normals` so native Rust computes smooth vertex normals without JS CPU cost. */
  geometry(geo: Geometry3D, opts?: Omit<Mesh3dSpec, "primitive">): void;
  /** Revolved surface from `[radius, y]` profile pairs (pedestals, columns, chalices, necks). Leaves normals to native Rust. */
  lathe(
    profile: Array<[number, number]>,
    opts?: Omit<Mesh3dSpec, "primitive"> & {
      segments?: number;
      phiStart?: number;
      phiLength?: number;
      capBottom?: boolean;
      capTop?: boolean;
    },
  ): void;
  /** Sculpted surface lofted through stacked 3D contour rings (organic busts, faces, hulls). Auto-orients outward winding and computes smooth normals natively in Rust. */
  loft(
    rings: Array<Array<Vec3>>,
    opts?: Omit<Mesh3dSpec, "primitive"> & { closed?: boolean; capBottom?: boolean; capTop?: boolean },
  ): void;
  /** Parallel-transport swept tube along a 3D path (hair curls, visors, ribbons, cables). `radius` and optional `radiusY` accept a number, per-point array, or `(t, i) => number`. */
  tube(
    path: Array<Vec3>,
    radius?: number | number[] | ((t: number, index: number) => number),
    opts?: Omit<Mesh3dSpec, "primitive"> & {
      radialSegments?: number;
      radiusY?: number | number[] | ((t: number, index: number) => number);
      closed?: boolean;
      caps?: boolean;
    },
  ): void;
  /** Concave-safe 2D polygon extrusion centered along Z (`-depth/2 .. +depth/2`) with crisp creased side walls (laurel leaves, crowns, Greek keys, emblems). */
  extrude(polygon2d: Array<[number, number]>, depth?: number, opts?: Omit<Mesh3dSpec, "primitive">): void;
  /** Static glTF 2.0 model ("asset://ship.glb"). Its own materials are used; transform/castShadow/opacity/wgsl apply. */
  model(uri: string, opts?: Omit<Mesh3dSpec, "primitive" | keyof Material3D> & Pick<Material3D, "opacity" | "wgsl" | "uniforms">): void;
  /** Many copies of one mesh in one draw (stars, particles, grids). Up to 16384. */
  instances(what: Primitive3D | Geometry3D, transforms: Instance3D[], opts?: Omit<Mesh3dSpec, "primitive">): void;
  /** Meshes created inside `fn` inherit this transform (nest freely). */
  group(transform: Transform3D, fn: () => void): void;
  environment(opts: Environment3dSpec): void;
  fog(opts: NonNullable<Scene3dSpec["fog"]>): void;
  bloom(opts?: NonNullable<Scene3dSpec["bloom"]>): void;
  toneMapping(mode: NonNullable<Scene3dSpec["toneMapping"]>): void;
  exposure(value: number): void;
  /** Enables/configures the 60fps animation loop (`true`, `false`, or `{ fps?: number; time?: number }`). */
  animate(enabled?: boolean | { fps?: number; time?: number }): void;
  /** Enables built-in drag/scroll orbit camera around `camera.target`. */
  orbit(enabled?: boolean): void;
  /** Fullscreen WGSL background layer (same contract as `<shader>`: uniform `u: LightItUpUniforms { resolution_time: vec4<f32>(w,h,time,aspect), params0, params1, fft: array<vec4<f32>,4> }`, helper `fft_band(idx)`, input `in: VsOut { uv, ndc }`; pass a fragment body returning `vec4<f32>` or a full `@fragment fn fs_main(in: VsOut) -> @location(0) vec4<f32>`). */
  shader(wgsl: string, opts?: { time?: number; uniforms?: number[]; audioBands?: number[] }): void;
  /** Widget pixel (x right, y down, needs width/height props) → world point on the plane through
   *  camera.target facing the camera, moved `depth` units toward the camera. */
  pixelToWorld(x: number, y: number, depth?: number): Vec3;
  /** World units per widget pixel on that plane (e.g. radius = 40 * ctx.worldPerPixel()). */
  worldPerPixel(depth?: number): number;
}

// All hooks below are injected as AMBIENT GLOBALS in the QuickJS widget runtime (no `import` needed).
export declare function useSource(topic: "system.time"): TimeSourceData;
export declare function useSource(topic: "system.cpu"): CpuSourceData;
export declare function useSource(topic: "system.memory"): MemorySourceData;
export declare function useSource(topic: "system.gpu"): GpuSourceData;
export declare function useSource(topic: "system.disk"): DiskSourceData;
export declare function useSource(topic: "system.network"): NetworkSourceData;
export declare function useSource(topic: "system.battery"): BatterySourceData;
export declare function useSource(topic: "audio.volume"): AudioVolumeData;
export declare function useSource(topic: "audio.fft"): AudioFftData;
export declare function useSource(topic: "display.brightness"): DisplayBrightnessData;
export declare function useSource(topic: "media.now_playing"): MediaNowPlayingData;
export declare function useSource(topic: "os.window"): OsWindowData;
export declare function useSource(topic: "os.recycle_bin"): OsRecycleBinData;
export declare function useSource(topic: "os.wifi"): OsWifiData;
export declare function useSource(topic: "os.bluetooth"): OsBluetoothData;
export declare function useSource<T = Record<string, unknown>>(topic: SourceTopic): T;

export declare function useState<T>(initial: T | (() => T)): [T, (next: T | ((prev: T) => T)) => void];
export declare function usePersistedState<T>(key: string, initial: T | (() => T)): [T, (next: T | ((prev: T) => T)) => void];
export declare function useAction(id: string): ((args?: Record<string, unknown>) => void) & { id: string };
export declare function useTheme(): Record<string, string | number>;
export declare function useConfig<T = Record<string, unknown>>(): T;

export interface BaseElementProps {
  key?: string | number;
  className?: string;
  style?: StyleProps;
  children?: unknown;
  onClick?: (ev: { x?: number; y?: number; key?: string }) => void;
  /** Fired on mouse wheel scroll (`delta` is standard Win32 wheel units, `±120` per detent, coalesced under bursts). */
  onWheel?: (ev: { delta?: number; key?: string }) => void;
  /** Fired while pressing/dragging with mouse capture (`ratio` clamped `0..1`, `value` for `<slider>`). */
  onDrag?: (ev: { ratio?: number; value?: number; x?: number; y?: number; key?: string }) => void;
}

declare global {
  namespace JSX {
    interface IntrinsicElements {
      div: BaseElementProps;
      span: BaseElementProps;
      p: BaseElementProps;
      canvas: BaseElementProps & { width: number; height: number; draw: (ctx: CanvasContext2D) => void };
      canvas3d: BaseElementProps & {
        width: number;
        height: number;
        animate?: boolean | { fps?: number };
        fps?: number;
        time?: number;
        orbit?: boolean;
        onMeshClick?: (ev: { hit: PickHit3D | null; x?: number; y?: number; key?: string }) => void;
        onMeshHover?: (ev: { hit: PickHit3D | null; x?: number; y?: number; key?: string }) => void;
        draw: (ctx: CanvasContext3D, frame: Frame3D) => void;
      };
      scene3d: BaseElementProps & Scene3dSpec & { width: number; height: number };
      shader: BaseElementProps & { width: number; height: number; wgsl: string; time?: number; uniforms?: number[]; audioBands?: number[] };
      /** Path string in `d` (preferred) or `path`; stroke/fill/strokeWidth live on `style`. */
      svg: BaseElementProps & { d?: string; path?: string; width?: number; height?: number };
      img: BaseElementProps & { src: string; width?: number; height?: number };
      /** Native Win32 slider bar (`style.color` sets active fill/thumb accent; supports jump-on-press + mouse capture). */
      slider: BaseElementProps & { value: number; min?: number; max?: number; onChange?: (ev: { value: number; ratio: number }) => void };
      input: BaseElementProps & { value?: string; placeholder?: string; onChange?: (ev: { value: string }) => void };
    }
  }
}
