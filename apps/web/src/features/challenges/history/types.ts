export interface Resource {
  readonly bytes: number;
  readonly sha256: string;
  readonly mime: string;
}
export interface HistoryEntry {
  readonly key: string;
  readonly runtimeId: string;
  readonly prefix: string;
  readonly worker: string;
  readonly core: string;
  readonly identity: {
    readonly modelVersion: string;
    readonly simVersion: string;
    readonly contentVersion: string;
    readonly catalogVersion: string;
    readonly priceVersions: readonly string[];
    readonly coreSha256: string;
    readonly moduleHashes: Readonly<Record<string, string>>;
  };
  readonly resources: Readonly<Record<string, Resource>>;
  readonly locales: Readonly<Record<string, string>>;
}
export interface HistoryRegistry {
  readonly schema: 1;
  readonly version: string;
  readonly entries: readonly HistoryEntry[];
}
export interface SavedHistory {
  key: string;
  ownerId: string | null;
  attemptId: string;
  contentVersion: string;
  simVersion: string;
  historical: boolean;
  progress: unknown;
  stages: { ordinal: number; stageId: string; stars: number; inputHash: string }[];
  final:
    | null
    | { pending: true }
    | { pending: false; passed: boolean; stars: number; inputHash: string };
}
export interface HistoryPage {
  rows: SavedHistory[];
  next: string | null;
}
export class HistoryError extends Error {
  constructor(readonly code: "invalid" | "unavailable" | "changed" | "pending") {
    super(`history.${code}`);
  }
}
