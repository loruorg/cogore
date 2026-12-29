import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { firstLiveFrame } from "./first-live-frame";

const frames = new Map<number, FrameRequestCallback>();
let id = 0;
beforeEach(() => {
  frames.clear();
  vi.stubGlobal("requestAnimationFrame", (callback: FrameRequestCallback) => {
    frames.set(++id, callback);
    return id;
  });
  vi.stubGlobal("cancelAnimationFrame", (key: number) => frames.delete(key));
});
afterEach(() => vi.unstubAllGlobals());
function paint() {
  const pending = [...frames.values()];
  frames.clear();
  for (const callback of pending) callback(performance.now());
}
function deferred() {
  let resolve!: () => void, reject!: (error: Error) => void;
  const promise = new Promise<void>((yes, no) => {
    resolve = yes;
    reject = no;
  });
  return { promise, resolve, reject };
}

it("waits for the renderer reply and a paint opportunity, then runs once", async () => {
  const image = deferred(),
    notify = vi.fn(),
    retry = vi.fn(),
    gate = firstLiveFrame(notify, retry);
  gate.offer(
    () => true,
    () => image.promise,
  );
  paint();
  paint();
  expect(notify).not.toHaveBeenCalled();
  image.resolve();
  await image.promise;
  paint();
  expect(notify).not.toHaveBeenCalled();
  paint();
  expect(notify).toHaveBeenCalledOnce();
  const unused = vi.fn();
  gate.offer(() => true, unused);
  expect(unused).not.toHaveBeenCalled();
  expect(retry).not.toHaveBeenCalled();
});

it("rejects an image invalidated between rendering opportunities", () => {
  const notify = vi.fn(),
    retry = vi.fn(),
    gate = firstLiveFrame(notify, retry);
  let current = true;
  gate.offer(() => current);
  paint();
  current = false;
  paint();
  expect(notify).not.toHaveBeenCalled();
  expect(retry).toHaveBeenCalledOnce();
  current = true;
  gate.offer(() => current);
  paint();
  paint();
  expect(notify).toHaveBeenCalledOnce();
});

it("ignores a former worker after reset and accepts the fallback image", async () => {
  const image = deferred(),
    notify = vi.fn(),
    gate = firstLiveFrame(notify, vi.fn());
  gate.offer(
    () => true,
    () => image.promise,
  );
  gate.reset();
  gate.offer(() => true);
  image.resolve();
  await image.promise;
  paint();
  paint();
  expect(notify).toHaveBeenCalledOnce();
});

it("retries a failed image without an unhandled rejection", async () => {
  const image = deferred(),
    notify = vi.fn(),
    retry = vi.fn(),
    gate = firstLiveFrame(notify, retry);
  gate.offer(
    () => true,
    () => image.promise,
  );
  image.reject(new Error("Worker closed"));
  await Promise.resolve();
  expect(retry).toHaveBeenCalledOnce();
  expect(gate.needed).toBe(true);
  gate.offer(() => true);
  paint();
  paint();
  expect(notify).toHaveBeenCalledOnce();
});

it("cancels pending frames and late worker replies on disposal", async () => {
  const notify = vi.fn(),
    retry = vi.fn(),
    gate = firstLiveFrame(notify, retry),
    image = deferred();
  gate.offer(() => true);
  paint();
  gate.reset();
  gate.offer(
    () => true,
    () => image.promise,
  );
  gate.dispose();
  image.resolve();
  await image.promise;
  paint();
  paint();
  expect(frames.size).toBe(0);
  expect(notify).not.toHaveBeenCalled();
  expect(retry).not.toHaveBeenCalled();
});
