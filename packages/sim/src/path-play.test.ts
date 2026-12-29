import type { BoardSnapshot } from "@cogore/schema";
import { expect, it, vi } from "vitest";
import type { RunOptions } from "./api";
import { createPathPlayRegistry, pathGradeSummary, pathRunFields } from "./path-play";
import type { PathBuild, PathPrivateWorker } from "./path-private-types";

const board = {
  schema: 1,
  catalogVersion: "fixed",
  priceTable: "fixed",
  parts: [],
  connections: [],
  zones: [],
} as BoardSnapshot;
const build = {} as PathBuild;
const grade = JSON.stringify({
  schema: 1,
  levelId: "light-07",
  gradeHash: "ab".repeat(32),
  report: { pass: true, ticksCompleted: 1 },
  postmortem: [],
});
function client(): PathPrivateWorker {
  return {
    load: vi.fn(async () => {}),
    checkBoard: vi.fn(async () => '{"valid":true}'),
    grade: vi.fn(async () => grade),
    open: vi.fn(async () => "{}"),
    run: vi.fn(async () => "{}"),
    command: vi.fn(async () => "{}"),
    dispose: vi.fn(),
  };
}
const registry = (native = client()) => ({
  native,
  play: createPathPlayRegistry([{ PATH_BUILD: build, PATH_LEVEL_IDS: ["light-07"] }], () => native),
});
function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((r) => {
    resolve = r;
  });
  return { promise, resolve };
}
it("selects only a fixed known level and uses its grade hash", async () => {
  const { native, play } = registry();
  expect(play.has("light-07")).toBe(true);
  expect(play.has("other")).toBe(false);
  await expect(play.load("other")).rejects.toThrow("checked build");
  const session = await play.load("light-07");
  await session.setBoard(board);
  const selection = {
    controls: [{ kind: "distance" as const, controlId: "distance", valueUm: 1500000000000 }],
  };
  const result = await session.run({
    pathSelection: selection,
    visual: false,
    timeline: true,
    hintTier: 1,
  });
  expect(result.hash).toEqual(Array(32).fill(171));
  expect(result.finalFrame).toBeNull();
  expect(result.timeline.frameCount).toBe(0);
  expect(native.grade).toHaveBeenCalledWith(
    JSON.stringify({ board, options: { hintTier: 1 }, selection }),
    "null",
  );
  session.dispose();
  session.dispose();
  expect(native.dispose).toHaveBeenCalledTimes(1);
  await expect(session.run({})).rejects.toThrow("changed");
});
it("rejects caller authority and simulation overrides", () => {
  for (const key of [
    "lab",
    "par",
    "checkpoint",
    "sandbox",
    "executor",
    "results",
    "core",
    "resource",
  ])
    expect(() => pathRunFields(board, { [key]: {} } as RunOptions)).toThrow("override");
  expect(() => pathRunFields(board, { pathSelection: null } as unknown as RunOptions)).toThrow(
    "null",
  );
  expect(pathRunFields(board, { visual: false, timeline: false })).toEqual({ board, options: {} });
});
it("sends Survive checkpoints at the top level and rejects bad ones", () => {
  const checkpoints = [{ tick: 20, board }];
  expect(pathRunFields(board, { checkpoints } as RunOptions)).toEqual({
    board,
    options: {},
    checkpoints,
  });
  for (const bad of [{}, [{ tick: 1.5, board }], [{ tick: -1, board }], [{ tick: 2 }], [null]])
    expect(() => pathRunFields(board, { checkpoints: bad } as unknown as RunOptions)).toThrow(
      "checkpoints",
    );
});
it("rejects duplicate fixed IDs and a foreign grade identity", () => {
  expect(() => createPathPlayRegistry([{ PATH_BUILD: build, PATH_LEVEL_IDS: ["a", "a"] }])).toThrow(
    "repeated",
  );
  expect(() => pathGradeSummary(grade, "foreign")).toThrow("identity");
  expect(() =>
    pathGradeSummary(grade.replace("ab".repeat(32), "zz".repeat(32)), "light-07"),
  ).toThrow("identity");
});
it("copies each checked board and requires it before grading", async () => {
  const { native, play } = registry(),
    session = await play.load("light-07");
  await expect(session.run({})).rejects.toThrow("board first");
  const input = structuredClone(board);
  await session.setBoard(input);
  input.catalogVersion = "changed";
  await session.run({});
  expect(JSON.parse(vi.mocked(native.grade).mock.calls[0]?.[0] ?? "{}").board.catalogVersion).toBe(
    "fixed",
  );
});
it("rejects an old check after a later board and keeps the later board", async () => {
  const { native, play } = registry(),
    session = await play.load("light-07"),
    old = deferred<string>();
  vi.mocked(native.checkBoard).mockImplementationOnce(() => old.promise);
  const pending = session.setBoard(board);
  const next = { ...board, priceTable: "next" };
  await session.setBoard(next);
  old.resolve('{"valid":true}');
  await expect(pending).rejects.toThrow("changed");
  await session.run({});
  expect(JSON.parse(vi.mocked(native.grade).mock.calls[0]?.[0] ?? "{}").board.priceTable).toBe(
    "next",
  );
});
it("rejects a grade after the board changes", async () => {
  const { native, play } = registry(),
    session = await play.load("light-07"),
    old = deferred<string>();
  await session.setBoard(board);
  vi.mocked(native.grade).mockImplementationOnce(() => old.promise);
  const pending = session.run({});
  await session.setBoard({ ...board, priceTable: "next" });
  old.resolve(grade);
  await expect(pending).rejects.toThrow("changed");
});
it("disposes a load when its caller cancels", async () => {
  const { native, play } = registry(),
    wait = deferred<void>(),
    control = new AbortController();
  vi.mocked(native.load).mockImplementationOnce(() => wait.promise);
  const pending = play.load("light-07", control.signal);
  control.abort();
  expect(native.dispose).toHaveBeenCalled();
  wait.resolve();
  await expect(pending).rejects.toThrow("cancelled");
});
it("keeps two loaded sessions independent", async () => {
  const clients = [client(), client()],
    play = createPathPlayRegistry(
      [{ PATH_BUILD: build, PATH_LEVEL_IDS: ["light-07"] }],
      () => clients.shift()!,
    );
  const a = await play.load("light-07"),
    b = await play.load("light-07");
  await a.setBoard(board);
  await b.setBoard(board);
  a.dispose();
  expect((await b.run({})).report.pass).toBe(true);
});
