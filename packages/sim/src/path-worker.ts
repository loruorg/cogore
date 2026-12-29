import { parseLabIntegerJson } from "@cogore/schema";
import type { PathNativeHost, PathPrivateWorker } from "./path-private-types";

const INPUT = 2 * 1024 * 1024;
const OUTPUT = 32 * 1024 * 1024;
function rawString(value: unknown, limit: number): asserts value is string {
  if (
    typeof value !== "string" ||
    value.length > limit ||
    new TextEncoder().encode(value).length > limit
  )
    throw new Error("Path text exceeds its byte limit.");
  // Do not let UTF-16 replacement change the raw bytes before the native reader.
  for (let i = 0; i < value.length; i++) {
    const code = value.charCodeAt(i);
    if (code >= 0xd800 && code <= 0xdbff) {
      const low = value.charCodeAt(++i);
      if (!(low >= 0xdc00 && low <= 0xdfff)) throw new Error("Invalid Unicode input.");
    } else if (code >= 0xdc00 && code <= 0xdfff) throw new Error("Invalid Unicode input.");
  }
}
function id(value: unknown, limit: number): asserts value is string {
  if (typeof value !== "string" || value.length > limit || !/^[A-Za-z0-9_-]+$/.test(value))
    throw new Error("The Path identifier is invalid.");
}
function control(raw: string): void {
  rawString(raw, INPUT);
  const value = parseLabIntegerJson(raw, 256);
  if (!value || typeof value !== "object" || Array.isArray(value))
    throw new Error("The Path control command is invalid.");
  const row = value as Record<string, unknown>;
  id(row.session, 128);
  let keys: string[];
  if (row.kind === "step") {
    keys = ["kind", "maxEvents", "session"];
    if (
      typeof row.maxEvents !== "number" ||
      !Number.isSafeInteger(row.maxEvents) ||
      Object.is(row.maxEvents, -0) ||
      row.maxEvents < 1 ||
      row.maxEvents > 256
    )
      throw new Error("The Path step count is invalid.");
  } else if (row.kind === "scrub") {
    keys = ["cursor", "kind", "session"];
    if (
      typeof row.cursor !== "number" ||
      !Number.isSafeInteger(row.cursor) ||
      Object.is(row.cursor, -0) ||
      row.cursor < 0 ||
      row.cursor > 524288
    )
      throw new Error("The Path cursor is invalid.");
  } else if (row.kind === "close") keys = ["kind", "session"];
  else throw new Error("Only Path step, scrub and close commands are permitted.");
  if (Object.keys(row).sort().join(",") !== keys.join(","))
    throw new Error("The Path command has missing or extra fields.");
}
/** Dedicated worker state. Load/close cancels pending work before an await can publish it. */
export function createPrivatePathWorker(
  loadPack: (generation: number, signal: AbortSignal) => Promise<PathNativeHost>,
): PathPrivateWorker {
  let generation = 0,
    disposed = false,
    levelId: string | undefined,
    host: PathNativeHost | undefined;
  let controller: AbortController | undefined, loading: Promise<void> | undefined;
  let tail: Promise<unknown> = Promise.resolve();
  const check = (epoch: number) => {
    if (disposed || epoch !== generation) throw new Error("The Path generation is closed.");
  };
  /**
   * Free a host after the last queued call on it ends. The native code cannot free a host
   * during one of its calls (it reports a borrowed value), for example when a call leads to a
   * dispose before it returns.
   */
  const release = (old: PathNativeHost | undefined) => {
    if (!old) return;
    const free = () => {
      try {
        old.free();
      } catch {
        // No later call uses this host. The next loads use new hosts.
      }
    };
    tail = tail.then(free, free);
  };
  const reset = () => {
    if (generation === 0xffff_ffff) throw new Error("The Path generation is exhausted.");
    generation++;
    controller?.abort();
    controller = undefined;
    release(host);
    host = undefined;
    levelId = undefined;
    loading = undefined;
  };
  function command(operation: (native: PathNativeHost, level: string) => string): Promise<string> {
    const epoch = generation;
    const next = tail.then(async () => {
      check(epoch);
      await loading;
      check(epoch);
      if (!host || !levelId) throw new Error("Load a checked Path level first.");
      const result = operation(host, levelId);
      check(epoch);
      rawString(result, OUTPUT);
      return result;
    });
    tail = next.then(
      () => undefined,
      () => undefined,
    );
    return next;
  }
  return {
    async load(selectedId) {
      if (disposed) throw new Error("The Path worker is disposed.");
      id(selectedId, 128);
      reset();
      const epoch = generation;
      controller = new AbortController();
      const signal = controller.signal;
      const pending = loadPack(epoch, signal).then((candidate) => {
        try {
          check(epoch);
          candidate.select_level(selectedId);
          check(epoch);
          host = candidate;
          levelId = selectedId;
        } catch (error) {
          candidate.free();
          throw error;
        }
      });
      loading = pending;
      try {
        await pending;
        check(epoch);
      } catch (error) {
        if (epoch === generation) {
          release(host);
          host = undefined;
          levelId = undefined;
          loading = undefined;
        }
        throw error;
      }
    },
    async open(playerRequest, pathSetId) {
      rawString(playerRequest, INPUT);
      id(pathSetId, 32);
      return command((native, level) => native.open(level, playerRequest, pathSetId));
    },
    async run(playerRequest, detail) {
      rawString(playerRequest, INPUT);
      if (detail !== "full" && detail !== "summary") throw new Error("The Path detail is invalid.");
      return command((native, level) => native.run(level, playerRequest, detail));
    },
    async checkBoard(board) {
      rawString(board, INPUT);
      return command((native, level) => {
        if (!native.check_board) throw new Error("This Path pack has no board check entry.");
        return native.check_board(level, board);
      });
    },
    async grade(playerRequest, answer) {
      rawString(playerRequest, INPUT);
      rawString(answer, INPUT);
      return command((native, level) => native.grade(level, playerRequest, answer));
    },
    async command(raw) {
      control(raw);
      return command((native) => native.command(raw));
    },
    dispose() {
      if (disposed) return;
      disposed = true;
      controller?.abort();
      controller = undefined;
      release(host);
      host = undefined;
      levelId = undefined;
      loading = undefined;
    },
  };
}
