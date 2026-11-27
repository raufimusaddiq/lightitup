// LightItUp Confined Codemode SDK (Milestone 2 Preview Surface)

export interface DesktopContext {
  monitors: Array<{
    index: number;
    id: string;
    name: string;
    isPrimary: boolean;
    bounds: { x: number; y: number; width: number; height: number };
    workArea: { x: number; y: number; width: number; height: number };
    scaleFactor: number;
  }>;
  suggestedRect?: { x: number; y: number; width: number; height: number };
}

export interface EngineApi {
  desktop: {
    context(opts?: { prefer?: string; width?: number; height?: number; wallpaperCrop?: boolean }): Promise<DesktopContext>;
  };
  widgets: {
    previewDraft(opts: Record<string, unknown>): Promise<unknown>;
    upsert(opts: Record<string, unknown>): Promise<unknown>;
    inspect(id: string, opts?: { screenshot?: boolean }): Promise<unknown>;
    rollback(id: string): Promise<unknown>;
  };
  sources: {
    test(spec: Record<string, unknown>): Promise<unknown>;
    mock(topic: string, data: unknown): Promise<void>;
  };
}

export declare const engine: EngineApi;
