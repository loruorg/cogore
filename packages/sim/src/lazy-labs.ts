/** This module has no static lab import. The worker supplies a split import. */
export interface LabModule {
  default(): Promise<unknown>;
  sim_version(): string;
  lab_json(input: string): string;
  run_json(input: string, prices: string): string;
  WasmLabSession?: {
    new (level: string, prices: string, catalogVersion: string): LabSession;
    work_queue_v2?(level: string, prices: string, catalog: string): LabSession;
  };
}

export interface LabSession {
  set_board(board: string): string;
  input_json(options: string): string;
  run(options: string): string;
  run_summary?(options: string): string;
  queue_start?(options: string): string;
  queue_step?(count: number): string;
  queue_finish?(): string;
  queue_scrub?(cursor: number): string;
  free(): void;
}

export function createLabLoader(load: () => Promise<LabModule>, version: () => string) {
  let pending: Promise<LabModule> | undefined;
  return () => {
    pending ??= load()
      .then(async (module) => {
        await module.default();
        if (module.sim_version() !== version())
          throw new Error("Lab simulator version does not match core.");
        return module;
      })
      .catch((error) => {
        pending = undefined;
        throw error;
      });
    return pending;
  };
}

interface LabHost {
  run?(options: string): string;
  input_json?(options: string): string;
}

/** The optional combined API is only for the held, pre-split public build. */
export function createLabCalls(
  load: (() => Promise<LabModule>) | undefined,
  version: () => string,
  combinedLab?: (input: string) => string,
) {
  const get = load ? createLabLoader(load, version) : undefined;
  function unavailable(): never {
    throw new Error("The lab simulator module is not available in this build.");
  }
  return {
    async session(level: string, prices: string, catalogVersion: string, queueCatalog?: string) {
      if (queueCatalog !== undefined) {
        if (!get) return unavailable();
        const module = await get();
        if (!module.WasmLabSession?.work_queue_v2)
          throw new Error("This simulator does not support the V2 queue catalog.");
        return module.WasmLabSession.work_queue_v2(level, prices, queueCatalog);
      }
      if (!get) {
        if (combinedLab) return undefined;
        return unavailable();
      }
      const module = await get();
      // The frozen, first split module uses core's native input builder.
      // New core/lab pairs use this typed session and need no core lab codec.
      return module.WasmLabSession
        ? new module.WasmLabSession(level, prices, catalogVersion)
        : undefined;
    },
    async lab(input: string): Promise<string> {
      if (get) return (await get()).lab_json(input);
      return combinedLab ? combinedLab(input) : unavailable();
    },
    async run(host: object, options: string, prices: string): Promise<string> {
      // Current core modules have neither legacy method. Check the held API
      // only when a matching lab session is not available.
      const legacy = host as LabHost;
      if (get) {
        if (typeof legacy.input_json !== "function")
          throw new Error("Core cannot supply the native lab input.");
        const input = legacy.input_json(options);
        return (await get()).run_json(input, prices);
      }
      return combinedLab && typeof legacy.run === "function" ? legacy.run(options) : unavailable();
    },
  };
}
