// LightItUp Confined Codemode SDK (v0.2.0)

export interface WallpaperPalette {
  dominantHex: string;
  accentHex: string;
  averageLuminance: number;
  isDark: boolean;
  recommendedTextHex: string;
  contrastRatio: number;
}

export interface Gpu3dCapabilities {
  available: boolean;
  adapterName?: string | null;
  backend: string;
  features: string[];
  primitives: string[];
  error?: string | null;
}

export interface DesktopContext {
  desktopHost: Record<string, unknown>;
  wallpaperPath?: string | null;
  wallpaperPalette?: WallpaperPalette | null;
  gpu3d: Gpu3dCapabilities;
  webview2: { available: boolean; runtimeVersion?: string | null; loaderDllFound: boolean };
  monitors: Array<{
    index: number;
    id: string;
    name: string;
    isPrimary: boolean;
    bounds: { x: number; y: number; width: number; height: number };
    workArea: { x: number; y: number; width: number; height: number };
    scaleFactor: number;
  }>;
  activeWidgets: unknown[];
}

export interface EngineApi {
  desktop: {
    context(): DesktopContext;
  };
  widgets: {
    list(): unknown[];
    previewDraft(opts: Record<string, unknown>): unknown;
    previewStates(opts: Record<string, unknown>): unknown;
    upsert(opts: { dir: string }): unknown;
    move(opts: Record<string, unknown>): unknown;
    stage(opts: { dir: string }): unknown;
    promote(opts: { id: string }): unknown;
    inspect(opts: { id: string; screenshotPath?: string }): unknown;
    reload(opts: { id: string }): unknown;
    rollback(opts: { id: string; revision?: number }): unknown;
    remove(opts: { id: string }): unknown;
    action(opts: { id: string; action: string; args?: Record<string, unknown> }): unknown;
  };
  sources: {
    list(): unknown[];
    read(topic: string): unknown;
    test(spec: Record<string, unknown>): unknown;
    push(opts: { topic: string; data: unknown; ttlMs?: number }): unknown;
  };
  groups: {
    list(): Record<string, string[]>;
    show(opts: { group: string }): unknown;
    hide(opts: { group: string }): unknown;
    toggle(opts: { group: string }): unknown;
    reload(opts: { group: string }): unknown;
  };
  policy: {
    get(): { mode: "balanced" | "strict" | "dev"; grants: Record<string, string[]> };
    set(opts: { mode: "balanced" | "strict" | "dev" }): unknown;
    approve(opts: { id: string; capability: string }): unknown;
  };
  hotkeys: {
    list(): unknown[];
    register(opts: { chord: string; command: string }): unknown;
    unregister(opts: { chord: string }): unknown;
  };
  theme: {
    get(): Record<string, unknown>;
    set(tokens: Record<string, unknown>): Record<string, unknown>;
  };
  render: {
    capabilities(): {
      canvas2d: string[];
      text: { textShadow: boolean; privateFonts: boolean };
      compositing: string;
      widgetHierarchy: string;
      builtinActions: string[];
      builtinActionSchemas: Record<string, { args: Record<string, string>; description: string }>;
      canvas3d: {
        gpu: Gpu3dCapabilities;
        tags: string[];
        primitives: string[];
        ctx: string[];
        meshBuilders: Record<string, string>;
        material: string;
        segments: string;
        lights: string;
        surfaceHook: string;
        skyHook: string;
        assets: string;
        wgslUniforms: string;
        fullscreenShaderContract: {
          uniforms: string;
          helpers: string;
          vertexOutput: string;
          entry: string;
        };
        drawCadence: string;
        guide: string;
      };
    };
  };
  daemon: {
    status(): Record<string, unknown>;
    editMode(opts?: { enabled?: boolean }): Record<string, unknown>;
  };
}

export declare const engine: EngineApi;
