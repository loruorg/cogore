import type { BoardCheck, BoardSnapshot, SimOutputSummary, TestReport } from "@cogore/schema";
import type { RunOptions } from "./api";
import { cachedPathAssetStore, createPathPackLoader } from "./path-assets";
import type { PathBuild, PathPrivateWorker } from "./path-private-types";
import { createPrivatePathWorker } from "./path-worker";

export interface PathPlayBuild {
  PATH_BUILD: PathBuild;
  PATH_LEVEL_IDS: readonly string[];
}
export interface PathPlaySession {
  setBoard(board: BoardSnapshot): Promise<BoardCheck>;
  run(options: RunOptions): Promise<SimOutputSummary>;
  dispose(): void;
}
export function pathRunFields(board: BoardSnapshot, options: RunOptions) {
  const allowed = new Set([
    "answer",
    "seed",
    "hintTier",
    "visual",
    "timeline",
    "pathSelection",
    "checkpoints",
  ]);
  if (Object.keys(options).some((key) => !allowed.has(key)))
    throw new Error("This Path run has an unsupported override.");
  // Survive levels send one board per wave build window. The grader checks the times.
  const checkpoints = options.checkpoints;
  if (
    checkpoints !== undefined &&
    (!Array.isArray(checkpoints) ||
      checkpoints.some(
        (point) =>
          !point ||
          typeof point !== "object" ||
          !Number.isInteger(point.tick) ||
          point.tick < 0 ||
          !point.board ||
          typeof point.board !== "object",
      ))
  )
    throw new Error("The Path checkpoints are invalid.");
  for (const key of ["visual", "timeline"] as const)
    if (options[key] !== undefined && typeof options[key] !== "boolean")
      throw new Error("The Path projection setting is invalid.");
  if (options.pathSelection === null) throw new Error("The Path selection cannot be null.");
  return {
    board,
    ...(options.seed === undefined ? {} : { seed: options.seed }),
    options: { ...(options.hintTier === undefined ? {} : { hintTier: options.hintTier }) },
    ...(options.pathSelection === undefined ? {} : { selection: options.pathSelection }),
    ...(checkpoints === undefined ? {} : { checkpoints }),
  };
}
export function pathGradeSummary(raw: string, levelId: string): SimOutputSummary {
  const value = JSON.parse(raw) as {
    schema: number;
    levelId: string;
    gradeHash: string;
    report: TestReport;
    postmortem: SimOutputSummary["postmortem"];
  };
  if (value.schema !== 1 || value.levelId !== levelId || !/^[a-f0-9]{64}$/.test(value.gradeHash))
    throw new Error("The Path grade identity differs from this level.");
  const hash = Array.from({ length: 32 }, (_, i) =>
    Number.parseInt(value.gradeHash.slice(2 * i, 2 * i + 2), 16),
  ) as SimOutputSummary["hash"];
  return {
    report: value.report,
    postmortem: value.postmortem,
    hash,
    finalFrame: null,
    timeline: {
      tickSeconds: 0.001,
      partIds: [],
      connectionIds: [],
      classIds: [],
      completedTicks: value.report.ticksCompleted,
      frameCount: 0,
    },
  };
}
/** Build records select resources; callers can select only a known level ID. */
export function createPathPlayRegistry(
  builds: readonly PathPlayBuild[],
  make: (build: PathBuild) => PathPrivateWorker = (build) =>
    createPrivatePathWorker(createPathPackLoader(build, cachedPathAssetStore())),
) {
  const records = new Map<string, PathBuild>();
  for (const row of builds) {
    if (!row.PATH_BUILD || !Array.isArray(row.PATH_LEVEL_IDS) || !row.PATH_LEVEL_IDS.length)
      throw new Error("The Path build has no checked level IDs.");
    for (const id of row.PATH_LEVEL_IDS) {
      if (!/^[a-z0-9]+(?:-[a-z0-9]+)*$/.test(id) || id.length > 128 || records.has(id))
        throw new Error("A Path build level ID is invalid or repeated.");
      records.set(id, row.PATH_BUILD);
    }
  }
  return {
    has(id: string) {
      return records.has(id);
    },
    async load(id: string, signal?: AbortSignal): Promise<PathPlaySession> {
      const build = records.get(id);
      if (!build) throw new Error("The Path level has no checked build.");
      if (signal?.aborted) throw new Error("The Path load was cancelled.");
      const client = make(build);
      const abort = () => client.dispose();
      signal?.addEventListener("abort", abort, { once: true });
      try {
        await client.load(id);
        if (signal?.aborted) throw new Error("The Path load was cancelled.");
      } catch (error) {
        client.dispose();
        throw error;
      } finally {
        signal?.removeEventListener("abort", abort);
      }
      let board: BoardSnapshot | undefined,
        generation = 0,
        closed = false;
      const current = (epoch: number) => {
        if (closed || epoch !== generation) throw new Error("The Path board or level changed.");
      };
      return {
        async setBoard(next) {
          const epoch = ++generation,
            copy = structuredClone(next);
          current(epoch);
          const check = JSON.parse(await client.checkBoard(JSON.stringify(copy))) as BoardCheck;
          current(epoch);
          board = copy;
          return check;
        },
        async run(options) {
          const epoch = generation;
          current(epoch);
          if (!board) throw new Error("Set the Path board first.");
          const request = pathRunFields(board, structuredClone(options));
          const grade = await client.grade(
            JSON.stringify(request),
            JSON.stringify(options.answer ?? null),
          );
          current(epoch);
          return pathGradeSummary(grade, id);
        },
        dispose() {
          if (!closed) {
            closed = true;
            generation++;
            client.dispose();
          }
        },
      };
    },
  };
}
