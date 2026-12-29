import type { PackAsset } from "@cogore/schema";

/** Private build adapter. These types are not part of the public command contract. */
export interface PathModuleAssets {
  coreJs: PackAsset;
  coreWasm: PackAsset;
  labsJs: PackAsset;
  labsWasm: PackAsset;
  grade?: { js: PackAsset; wasm: PackAsset };
}
export interface PathResources {
  schema: 1;
  capability: "path-v1";
  contentVersion: string;
  simVersion: string;
  core: PackAsset;
  catalogVersion: string;
  physics: PackAsset;
  partsExtension: PackAsset;
  partMap: PackAsset;
  boardPolicies: PackAsset;
  modules: PathModuleAssets;
}
export interface PathNativeHost {
  check_board?(levelId: string, board: string): string;
  select_level(levelId: string): void;
  open(levelId: string, playerRequest: string, pathSetId: string): string;
  run(levelId: string, playerRequest: string, detail: "full" | "summary"): string;
  grade(levelId: string, playerRequest: string, answer: string): string;
  command(raw: string): string;
  free(): void;
}
export interface PathCoreModule {
  default(input: { module_or_path: Uint8Array }): Promise<{ memory: WebAssembly.Memory }>;
  sim_version(): string;
}
export interface PathLabModule extends PathCoreModule {
  WasmPathHost: new (
    authority: string,
    manifest: Uint8Array,
    index: string,
    payload: Uint8Array,
    generation: number,
  ) => Omit<PathNativeHost, "grade"> & { run_for_grade?(level: string, request: string): string };
}
export interface PathGradeNativeHost {
  check_board?(levelId: string, generation: number, board: string): string;
  grade(levelId: string, generation: number, playerRequest: string, answer: string): string;
  free(): void;
}
export interface PathGradeModule extends PathCoreModule {
  WasmPathGradeHost: new (
    authority: string,
    manifest: Uint8Array,
    index: string,
    payload: Uint8Array,
    generation: number,
    levelId: string,
    execute: (checkedRequest: string) => string,
  ) => PathGradeNativeHost;
}
export interface PathBuild {
  baseUrl: string;
  manifest: PackAsset;
  modules: PathModuleAssets;
  coreImport(): Promise<PathCoreModule>;
  labsImport(): Promise<PathLabModule>;
  gradeImport?(): Promise<PathGradeModule>;
}
export interface PathAssetStore {
  commit?(url: string, bytes: Uint8Array): Promise<void>;
  invalidate?(url: string): Promise<void>;
  read(url: string, limit: number, signal: AbortSignal): Promise<Uint8Array>;
}
export interface PathPrivateWorker {
  checkBoard(board: string): Promise<string>;
  load(levelId: string): Promise<void>;
  open(playerRequest: string, pathSetId: string): Promise<string>;
  run(playerRequest: string, detail: "full" | "summary"): Promise<string>;
  grade(playerRequest: string, answer: string): Promise<string>;
  command(raw: string): Promise<string>;
  dispose(): void;
}
