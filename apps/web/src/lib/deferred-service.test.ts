import { afterEach, beforeEach, expect, it, vi } from "vitest";

const settle = async () => {
  for (let i = 0; i < 30; i++) await Promise.resolve();
};
function pending<T>() {
  let resolve!: (value: T) => void;
  let reject!: (cause: Error) => void;
  const promise = new Promise<T>((yes, no) => {
    resolve = yes;
    reject = no;
  });
  return { promise, resolve, reject };
}
beforeEach(() => {
  vi.resetModules();
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  vi.stubGlobal("window", new EventTarget());
  vi.stubGlobal("document", new EventTarget());
  vi.stubGlobal("navigator", { onLine: true });
});
afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});
it("keeps automatic imports and queued work behind the online gate", async () => {
  const load = vi.fn(async () => 17),
    start = vi.fn(),
    work = vi.fn();
  const { deferredService } = await import("./deferred-service");
  const service = deferredService({ id: "uploads", load, start, work });
  Object.assign(navigator, { onLine: false });
  service.request(true);
  window.dispatchEvent(new Event("online"));
  await settle();
  expect(load).not.toHaveBeenCalled();
  Object.assign(navigator, { onLine: true });
  window.dispatchEvent(new Event("online"));
  await settle();
  expect(load).toHaveBeenCalledOnce();
  expect(start).toHaveBeenCalledExactlyOnceWith(17);
  expect(work).toHaveBeenCalledExactlyOnceWith(17);
  service.dispose();
});
it("deduplicates import and setup and retains work queued while the import is pending", async () => {
  const first = pending<number>(),
    load = vi.fn(() => first.promise),
    start = vi.fn(),
    work = vi.fn();
  const { deferredService } = await import("./deferred-service");
  const service = deferredService({ id: "uploads", load, start, work });
  service.request();
  await settle();
  service.request(true);
  service.request(true);
  first.resolve(9);
  await settle();
  expect(load).toHaveBeenCalledOnce();
  expect(start).toHaveBeenCalledOnce();
  expect(work).toHaveBeenCalledExactlyOnceWith(9);
  service.dispose();
});
it("retains an online event that races an import rejection and then completes queued work", async () => {
  const first = pending<number>();
  const load = vi
    .fn()
    .mockImplementationOnce(() => first.promise)
    .mockResolvedValue(3);
  const start = vi.fn(),
    work = vi.fn();
  const { deferredService } = await import("./deferred-service");
  const service = deferredService({ id: "uploads", load, start, work });
  service.request(true);
  await settle();
  window.dispatchEvent(new Event("online"));
  first.reject(Error("Connection lost"));
  await settle();
  expect(load).toHaveBeenCalledTimes(2);
  expect(start).toHaveBeenCalledOnce();
  expect(work).toHaveBeenCalledOnce();
  expect((await import("./service-failures")).hasServiceFailure()).toBe(false);
  service.dispose();
});
it("retains a queued request that arrives during successful setup", async () => {
  const setup = pending<void>(),
    start = vi.fn(() => setup.promise),
    work = vi.fn();
  const { deferredService } = await import("./deferred-service");
  const service = deferredService({ id: "uploads", load: async () => 7, start, work });
  service.request();
  await settle();
  expect(start).toHaveBeenCalledOnce();
  service.request(true);
  setup.resolve();
  await settle();
  expect(start).toHaveBeenCalledOnce();
  expect(work).toHaveBeenCalledExactlyOnceWith(7);
  service.dispose();
});
it("explicit Sync and automatic startup share one pending import", async () => {
  const first = pending<number>(),
    load = vi.fn(() => first.promise),
    start = vi.fn(),
    work = vi.fn();
  const { deferredService } = await import("./deferred-service");
  const service = deferredService({ id: "uploads", load, start, work });
  service.request(true);
  const explicit = service.explicit();
  await settle();
  expect(load).toHaveBeenCalledOnce();
  first.resolve(11);
  expect(await explicit).toBe(11);
  await settle();
  expect(start).toHaveBeenCalledOnce();
  expect(work).toHaveBeenCalledExactlyOnceWith(11);
  service.dispose();
});
it("leaves a cached same-URL failure visible without an import retry loop", async () => {
  const load = vi.fn().mockRejectedValue(Error("Cached module error"));
  const { deferredService } = await import("./deferred-service");
  const service = deferredService({ id: "boards", load, start: vi.fn() });
  service.request();
  await settle();
  expect(load).toHaveBeenCalledOnce();
  window.dispatchEvent(new Event("online"));
  await settle();
  expect(load).toHaveBeenCalledTimes(2);
  await vi.runAllTimersAsync();
  await settle();
  expect(load).toHaveBeenCalledTimes(2);
  expect((await import("./service-failures")).hasServiceFailure()).toBe(true);
  service.dispose();
});
it("explicit Sync can import before the online gate without starting automatic work", async () => {
  const load = vi.fn(async () => 8),
    start = vi.fn(),
    work = vi.fn();
  const { deferredService } = await import("./deferred-service");
  const service = deferredService({ id: "uploads", load, start, work });
  Object.assign(navigator, { onLine: false });
  service.request(true);
  expect(await service.explicit()).toBe(8);
  await settle();
  expect(start).not.toHaveBeenCalled();
  expect(work).not.toHaveBeenCalled();
  Object.assign(navigator, { onLine: true });
  window.dispatchEvent(new Event("online"));
  await settle();
  expect(load).toHaveBeenCalledOnce();
  expect(start).toHaveBeenCalledOnce();
  expect(work).toHaveBeenCalledOnce();
  service.dispose();
});
it("retries failed setup using its loaded module and clears only its own failure", async () => {
  const { serviceFailed, hasServiceFailure } = await import("./service-failures");
  const { deferredService } = await import("./deferred-service");
  const load = vi.fn(async () => 1),
    start = vi.fn().mockRejectedValueOnce(Error("Storage denied")).mockResolvedValue(undefined);
  const service = deferredService({ id: "offline", load, start });
  serviceFailed("uploads", true);
  service.request();
  await settle();
  window.dispatchEvent(new Event("online"));
  await settle();
  expect(load).toHaveBeenCalledOnce();
  expect(start).toHaveBeenCalledTimes(2);
  expect(hasServiceFailure()).toBe(true);
  serviceFailed("uploads", false);
  expect(hasServiceFailure()).toBe(false);
  service.dispose();
});
it("does not start or publish after disposal while import is pending", async () => {
  const first = pending<number>(),
    start = vi.fn();
  const { deferredService } = await import("./deferred-service");
  const service = deferredService({ id: "boards", load: () => first.promise, start });
  service.request();
  await settle();
  service.dispose();
  first.reject(Error("Late failure"));
  window.dispatchEvent(new Event("online"));
  await settle();
  expect(start).not.toHaveBeenCalled();
  expect((await import("./service-failures")).hasServiceFailure()).toBe(false);
});
it("an explicit import success does not clear a separate setup failure", async () => {
  const { hasServiceFailure } = await import("./service-failures");
  const { deferredService } = await import("./deferred-service");
  const load = vi.fn(async () => 4),
    start = vi.fn().mockRejectedValueOnce(Error("Setup denied")).mockResolvedValue(undefined);
  const service = deferredService({ id: "uploads", load, start });
  service.request();
  await settle();
  expect(hasServiceFailure()).toBe(true);
  expect(await service.explicit()).toBe(4);
  expect(hasServiceFailure()).toBe(true);
  expect(start).toHaveBeenCalledOnce();
  service.request();
  await settle();
  expect(start).toHaveBeenCalledTimes(2);
  expect(hasServiceFailure()).toBe(false);
  service.dispose();
});
it("does not start after disposal when its pending import succeeds", async () => {
  const first = pending<number>(),
    start = vi.fn(),
    work = vi.fn();
  const { deferredService } = await import("./deferred-service");
  const service = deferredService({ id: "boards", load: () => first.promise, start, work });
  service.request(true);
  await settle();
  service.dispose();
  first.resolve(5);
  window.dispatchEvent(new Event("online"));
  await settle();
  expect(start).not.toHaveBeenCalled();
  expect(work).not.toHaveBeenCalled();
});
