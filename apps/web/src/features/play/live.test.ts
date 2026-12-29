import type { BoardSnapshot, SimOutputSummary, Span } from "@cogore/schema";
import type { FrameLayout, FrameView, SimulatorClient, SimWorkerMessage } from "@cogore/sim";
import { describe, expect, it, vi } from "vitest";
import { homeLive } from "./live";

const board = (name: string) =>
  ({ parts: [{ id: name }], connections: [], zones: [] }) as unknown as BoardSnapshot;
const output = (name: string) =>
  ({
    report: { pass: name === "new" },
    hash: [1],
    timeline: { partIds: [name] },
    finalFrame: { parts: [{ cpu: 80 }] },
  }) as unknown as SimOutputSummary;
function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((done) => {
    resolve = done;
  });
  return { promise, resolve };
}
const settle = async () => {
  for (let i = 0; i < 20; i++) await Promise.resolve();
};
function setup(span?: Span) {
  const frames = new Set<(frame: FrameView, layout: FrameLayout) => void>();
  const messages = new Set<(message: SimWorkerMessage) => void>();
  const layouts = new Set<(layout: FrameLayout) => void>();
  let epoch = 0,
    name = "old";
  let layout: FrameLayout = {
    type: "layout",
    revision: 1,
    epoch,
    partIds: [name],
    connectionIds: ["api-db"],
    classIds: [],
    targets: [],
  };
  const api = {
    pause: vi.fn(async () => {}),
    setBoard: vi.fn(async (value: BoardSnapshot) => {
      name = value.parts[0]?.id ?? "";
      return { valid: true };
    }),
    run: vi.fn(async () => output(name)),
    start: vi.fn(async () => {
      layout = { ...layout, epoch: ++epoch, partIds: [name] };
      for (const listener of layouts) listener(layout);
    }),
  };
  const client = {
    api,
    onFrame: (listener: (frame: FrameView, layout: FrameLayout) => void) => {
      frames.add(listener);
      return () => frames.delete(listener);
    },
    onMessage: (listener: (message: SimWorkerMessage) => void) => {
      messages.add(listener);
      return () => messages.delete(listener);
    },
    onLayout: (listener: (layout: FrameLayout) => void) => {
      layouts.add(listener);
      listener(layout);
      return () => layouts.delete(listener);
    },
    dispose: vi.fn(),
  } as unknown as SimulatorClient;
  const received = vi.fn();
  let remove: (() => void) | undefined;
  const view = {
    trafficSource: vi.fn(
      (source?: { onFrame: (reader: typeof received) => () => void } | null, _span?: Span) => {
        remove?.();
        remove = source?.onFrame(received);
      },
    ),
    trafficControl: vi.fn(),
    metrics: vi.fn(),
  };
  const hooks = { busy: vi.fn(), error: vi.fn(), report: vi.fn() };
  const live = homeLive(
    client,
    view,
    { par: { costUsdMonth: 16, p99Ms: 100, parts: 1 } },
    hooks,
    span,
  );
  const frame = (complete = false, source = layout) => {
    return Promise.all(
      [...frames].map((listener) =>
        listener({ epoch: source.epoch, complete } as FrameView, source),
      ),
    );
  };
  const message = (message: SimWorkerMessage) => {
    for (const listener of messages) listener(message);
  };
  return {
    live,
    api,
    client,
    view,
    hooks,
    received,
    frames,
    messages,
    layouts,
    frame,
    message,
    layout: () => layout,
  };
}
describe("home live worker lifecycle", () => {
  it("keeps the level span when a scored check replaces the live board", async () => {
    for (const span of ["chip", "node", "rack", "datacenter", "region", "planet"] as const) {
      const s = setup(span);
      expect(s.view.trafficSource.mock.lastCall?.[1]).toBe(span);
      await s.live.check(board("new"));
      await settle();
      expect(s.view.trafficSource.mock.lastCall?.[1]).toBe(span);
      s.live.dispose();
    }
  });
  it("checks the real board before live start and sends binary frames and gauges directly to the view", async () => {
    const s = setup();
    await s.live.check(board("new"));
    await settle();
    expect(s.api.run).toHaveBeenCalledWith({
      par: { costUsdMonth: 16, p99Ms: 100, parts: 1 },
      timeline: true,
      visual: false,
    });
    expect(s.api.start).toHaveBeenCalledWith({
      par: { costUsdMonth: 16, p99Ms: 100, parts: 1 },
      timeline: false,
      visual: true,
      speed: 1,
    });
    const reports = s.hooks.report.mock.calls.length,
      busy = s.hooks.busy.mock.calls.length;
    s.frame();
    s.message({
      type: "frame",
      partCount: 1,
      gauges: new Uint8Array([40, 20, 10, 3, 0, 0, 1]).buffer,
    } as SimWorkerMessage);
    expect(s.received).toHaveBeenCalledOnce();
    expect(s.view.metrics.mock.lastCall?.[0].get("new")).toMatchObject({
      cpu: 40,
      queue: 3,
      state: "busy",
    });
    expect(s.hooks.report).toHaveBeenCalledTimes(reports);
    expect(s.hooks.busy).toHaveBeenCalledTimes(busy);
    s.live.dispose();
  });
  it("holds an async reader buffer and waits for that reader before a real completion restart", async () => {
    const s = setup();
    await s.live.check(board("new"));
    await settle();
    const wait = deferred<void>();
    s.received.mockImplementationOnce(() => wait.promise);
    const released = vi.fn();
    const delivery = s.frame(true).then(released);
    await settle();
    expect(released).not.toHaveBeenCalled();
    expect(s.api.start).toHaveBeenCalledTimes(1);
    wait.resolve();
    await delivery;
    await settle();
    expect(released).toHaveBeenCalledOnce();
    expect(s.api.start).toHaveBeenCalledTimes(2);
    s.live.dispose();
  });
  it("drops a completed async frame when a newer board check has started", async () => {
    const s = setup();
    await s.live.check(board("old"));
    await settle();
    const wait = deferred<void>();
    s.received.mockImplementationOnce(() => wait.promise);
    const delivery = s.frame(true);
    await s.live.check(board("new"));
    await settle();
    const starts = s.api.start.mock.calls.length;
    wait.resolve();
    await delivery;
    await settle();
    expect(s.api.start).toHaveBeenCalledTimes(starts);
    expect(s.hooks.report.mock.lastCall?.[1].parts[0].id).toBe("new");
    s.live.dispose();
  });
  it("drops an old validation and coalesces rapid edits before running the latest board", async () => {
    const s = setup(),
      wait = deferred<{ valid: boolean }>();
    s.api.setBoard.mockImplementationOnce(() => wait.promise);
    const old = s.live.check(board("old"));
    await settle();
    s.live.check(board("middle"));
    const latest = s.live.check(board("new"));
    wait.resolve({ valid: false });
    await old;
    await latest;
    await settle();
    expect(s.api.setBoard.mock.calls.map(([board]) => board.parts[0]?.id)).toEqual(["old", "new"]);
    expect(s.api.run).toHaveBeenCalledOnce();
    expect(s.api.start).toHaveBeenCalledOnce();
    expect(s.hooks.report.mock.lastCall?.[1].parts[0].id).toBe("new");
    expect(s.hooks.error.mock.calls.every(([value]) => value === "")).toBe(true);
    s.live.dispose();
  });
  it("does not publish a stale scored result or restart its traffic after an edit", async () => {
    const s = setup(),
      wait = deferred<SimOutputSummary>();
    s.api.run.mockImplementationOnce(() => wait.promise);
    const old = s.live.check(board("old"));
    await settle();
    const next = s.live.check(board("new"));
    wait.resolve(output("old"));
    await old;
    await next;
    await settle();
    expect(s.hooks.report).toHaveBeenCalledOnce();
    expect(s.hooks.report.mock.lastCall?.[0]?.report.pass).toBe(true);
    expect(s.api.start).toHaveBeenCalledOnce();
    s.live.dispose();
  });
  it("loops only after a real final binary frame and rejects an old epoch", async () => {
    const s = setup();
    await s.live.check(board("new"));
    await settle();
    const old = s.layout();
    s.message({ type: "complete", output: output("new") });
    await settle();
    expect(s.api.start).toHaveBeenCalledOnce();
    s.frame(true);
    s.frame(true);
    await settle();
    expect(s.api.start).toHaveBeenCalledTimes(2);
    const received = s.received.mock.calls.length;
    s.frame(true, old);
    await settle();
    expect(s.received).toHaveBeenCalledTimes(received);
    expect(s.api.start).toHaveBeenCalledTimes(2);
    expect(s.hooks.report).toHaveBeenCalledOnce();
    s.live.dispose();
  });
  it("pauses offscreen work and resumes without replacing the scored result", async () => {
    const s = setup();
    s.live.visibility(false);
    await s.live.check(board("new"));
    await settle();
    expect(s.api.start).not.toHaveBeenCalled();
    s.live.visibility(true);
    await settle();
    s.frame();
    expect(s.received).toHaveBeenCalledOnce();
    s.live.visibility(false);
    s.frame();
    await settle();
    expect(s.received).toHaveBeenCalledOnce();
    expect(s.view.trafficControl.mock.lastCall).toEqual([false]);
    s.live.visibility(true);
    await settle();
    s.frame();
    expect(s.api.run).toHaveBeenCalledOnce();
    expect(s.received).toHaveBeenCalledTimes(2);
    s.live.dispose();
  });
  it("resumes after rapid hidden and visible changes with a queued start between pauses", async () => {
    const s = setup();
    await s.live.check(board("new"));
    await settle();
    s.live.visibility(false);
    s.live.visibility(true);
    s.live.visibility(false);
    s.live.visibility(true);
    await settle();
    const calls = [
      ...s.api.start.mock.invocationCallOrder.map((order) => ({ order, method: "start" })),
      ...s.api.pause.mock.invocationCallOrder.map((order) => ({ order, method: "pause" })),
    ].sort((a, b) => a.order - b.order);
    expect(calls.at(-1)?.method).toBe("start");
    s.frame();
    expect(s.received).toHaveBeenCalledOnce();
    expect(s.view.trafficControl.mock.lastCall).toEqual([true]);
    expect(s.api.run).toHaveBeenCalledOnce();
    s.live.dispose();
  });
  it("stops on live errors, reports invalid designs, and recovers on the next edit", async () => {
    const s = setup();
    await s.live.check(board("new"));
    await settle();
    s.message({ type: "error", code: "fault", textKey: "sim.run.failed" });
    await settle();
    expect(s.hooks.error.mock.lastCall?.[0]).toContain("Change the board");
    const starts = s.api.start.mock.calls.length;
    s.frame(true);
    await settle();
    expect(s.api.start).toHaveBeenCalledTimes(starts);
    s.api.setBoard.mockResolvedValueOnce({ valid: false });
    await s.live.check(board("invalid"));
    await settle();
    expect(s.hooks.report.mock.lastCall?.[0]).toBeNull();
    await s.live.check(board("new"));
    await settle();
    expect(s.api.start).toHaveBeenCalledTimes(starts + 1);
    s.live.dispose();
  });
  it("handles start rejection and leaves no listeners or late callbacks after disposal", async () => {
    const s = setup();
    s.api.start.mockRejectedValueOnce(new Error("Start failed"));
    await s.live.check(board("new"));
    await settle();
    expect(s.hooks.error.mock.lastCall?.[0]).toBe("Start failed");
    const wait = deferred<SimOutputSummary>();
    s.api.run.mockImplementationOnce(() => wait.promise);
    const pending = s.live.check(board("old"));
    await settle();
    const calls = s.hooks.report.mock.calls.length;
    s.live.dispose();
    s.live.dispose();
    wait.resolve(output("old"));
    await pending;
    await settle();
    expect(s.frames.size + s.messages.size + s.layouts.size).toBe(0);
    expect(s.hooks.report).toHaveBeenCalledTimes(calls);
    expect(s.client.dispose).not.toHaveBeenCalled(); // The React owner disposes its one worker.
    expect(s.view.trafficSource.mock.lastCall).toEqual([undefined]);
  });
});
