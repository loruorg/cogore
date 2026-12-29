import { beforeEach, expect, it, vi } from "vitest";
import type { ApiTypes } from "../../lib/api";
import { beginPlayUpload } from "./submit-upload";

const state = vi.hoisted(() => ({ owner: null as string | null, queue: vi.fn() }));
vi.mock("../../state/player-store", () => ({
  getPlayer: () => (state.owner ? { id: state.owner } : null),
}));
vi.mock("../../state/outbox", () => ({ queueRun: state.queue }));
const body: ApiTypes["RunRequest"] = {
  levelRef: "signal-01",
  mode: "ranked",
  seed: "1",
  durationMs: 1000,
  hintTier: 0,
  checkpoints: [],
  board: {
    schema: 1,
    catalogVersion: "1",
    priceTable: "2026-10",
    parts: [],
    connections: [],
    zones: [],
  },
  clientReport: {
    simVersion: "1.1.0",
    pass: false,
    targets: [],
    limits: [],
    costUsdMonth: 0,
    invoice: [],
    p50Ms: 0,
    p99Ms: 0,
    parts: 0,
    availability: 1,
    correctness: {
      lostWrites: 0,
      staleReads: 0,
      readYourWritesViolations: 0,
      duplicates: 0,
      doubleSpends: 0,
      doubleBookings: 0,
      outOfOrder: 0,
      lateEventsDropped: 0,
      splitBrainWrites: 0,
    },
    classes: [],
    edits: null,
    stars: 0,
    compositeScore: 0,
    bottleneck: null,
    ticksCompleted: 1,
  },
};
beforeEach(() => {
  state.owner = "first";
  state.queue.mockReset();
  state.queue.mockResolvedValue("queued");
});
it("queues both failed and passing completed native reports for the captured owner", async () => {
  for (const pass of [false, true]) {
    const submit = beginPlayUpload();
    const result = { ...body, clientReport: { ...body.clientReport, pass } };
    expect(await submit(result, `run-${pass}`)).toBe("queued");
    expect(state.queue).toHaveBeenLastCalledWith("first", result, `run-${pass}`);
  }
});
it("does not queue a guest submission after sign-in", async () => {
  state.owner = null;
  const submit = beginPlayUpload();
  state.owner = "first";
  expect(await submit(body, "guest")).toBeNull();
  expect(state.queue).not.toHaveBeenCalled();
});
it("drops completion after sign-out or a different owner signs in", async () => {
  for (const owner of [null, "second"]) {
    state.owner = "first";
    const submit = beginPlayUpload();
    state.owner = owner;
    expect(await submit(body, "old-owner")).toBeNull();
  }
  expect(state.queue).not.toHaveBeenCalled();
});
it("keeps the captured owner on a queue operation that waits while the account changes", async () => {
  let release = () => {};
  state.queue.mockReturnValue(
    new Promise<string>((resolve) => {
      release = () => resolve("queued");
    }),
  );
  const pending = beginPlayUpload()(body, "waiting");
  state.owner = "second";
  release();
  expect(await pending).toBe("queued");
  expect(state.queue).toHaveBeenCalledExactlyOnceWith("first", body, "waiting");
});
it("retains the existing held-consent result and queue errors", async () => {
  state.queue.mockResolvedValueOnce(null);
  expect(await beginPlayUpload()(body, "held")).toBeNull();
  state.queue.mockRejectedValueOnce(new Error("storage failed"));
  await expect(beginPlayUpload()(body, "retry")).rejects.toThrow("storage failed");
});
