// LightItUp Native Widget SDK Type Definitions (v0.1.0)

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
  padding?: number | [number, number] | [number, number, number, number];
  paddingTop?: number;
  paddingRight?: number;
  paddingBottom?: number;
  paddingLeft?: number;
  margin?: number | [number, number] | [number, number, number, number];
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
  textShadow?: string;
  opacity?: number;
  backdropBlur?: "none" | "acrylic" | "mica" | "frosted";
  overflow?: "visible" | "hidden";
  _hover?: Partial<StyleProps>;
  _active?: Partial<StyleProps>;
  transition?: Record<string, unknown>;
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

export type Primitive3D =
  | "cube"
  | "box"
  | "sphere"
  | "icosphere"
  | "torus"
  | "cylinder"
  | "cone"
  | "octahedron"
  | "plane"
  | "ring";

export interface Camera3dSpec {
  position?: [number, number, number];
  target?: [number, number, number];
  up?: [number, number, number];
  fovDeg?: number;
  near?: number;
  far?: number;
}

export interface Light3dSpec {
  position?: [number, number, number];
  color?: string;
  intensity?: number;
  kind?: "directional" | "point";
}

export interface Mesh3dSpec {
  primitive?: Primitive3D | string;
  position?: [number, number, number];
  rotationDeg?: [number, number, number];
  rotation?: [number, number, number];
  scale?: [number, number, number] | number;
  color?: string;
  emissive?: string;
  metallic?: number;
  roughness?: number;
  opacity?: number;
  wireframe?: boolean;
  segments?: number;
}

export interface Shader3dSpec {
  wgsl: string;
  time?: number;
  uniforms?: number[];
  audioBands?: number[];
}

export interface Scene3dSpec {
  clearColor?: string;
  ambientColor?: string;
  ambientIntensity?: number;
  camera?: Camera3dSpec;
  lights?: Light3dSpec[];
  meshes?: Mesh3dSpec[];
  shader?: Shader3dSpec | null;
}

export interface CanvasContext3D {
  clear(color: string | null): void;
  ambient(color?: string, intensity?: number): void;
  camera(position: [number, number, number], target?: [number, number, number], opts?: Partial<Camera3dSpec>): void;
  light(position: [number, number, number], opts?: Partial<Light3dSpec>): void;
  mesh(primitive: Primitive3D | string, opts?: Omit<Mesh3dSpec, "primitive">): void;
  cube(opts?: Omit<Mesh3dSpec, "primitive">): void;
  box(opts?: Omit<Mesh3dSpec, "primitive">): void;
  sphere(opts?: Omit<Mesh3dSpec, "primitive">): void;
  icosphere(opts?: Omit<Mesh3dSpec, "primitive">): void;
  torus(opts?: Omit<Mesh3dSpec, "primitive">): void;
  cylinder(opts?: Omit<Mesh3dSpec, "primitive">): void;
  cone(opts?: Omit<Mesh3dSpec, "primitive">): void;
  octahedron(opts?: Omit<Mesh3dSpec, "primitive">): void;
  plane(opts?: Omit<Mesh3dSpec, "primitive">): void;
  ring(opts?: Omit<Mesh3dSpec, "primitive">): void;
  shader(wgsl: string, opts?: { time?: number; uniforms?: number[]; audioBands?: number[] }): void;
}

export declare function useSource(topic: "system.time"): TimeSourceData;
export declare function useSource(topic: "system.cpu"): CpuSourceData;
export declare function useSource(topic: "system.memory"): MemorySourceData;
export declare function useSource<T = Record<string, unknown>>(topic: SourceTopic): T;

export declare function useState<T>(initial: T | (() => T)): [T, (next: T | ((prev: T) => T)) => void];
export declare function usePersistedState<T>(key: string, initial: T | (() => T)): [T, (next: T | ((prev: T) => T)) => void];
export declare function useAction(id: string): ((args?: Record<string, unknown>) => void) & { id: string };
export declare function useTheme(): Record<string, string | number>;
export declare function useConfig<T = Record<string, unknown>>(): T;
