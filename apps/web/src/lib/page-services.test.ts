import { afterEach, beforeEach, expect, it, vi } from "vitest";

const { registerOffline, boardSync, startOutbox } = vi.hoisted(() => ({
  registerOffline: vi.fn(async () => {}),
  boardSync: vi.fn(),
  startOutbox: vi.fn(),
}));
vi.mock("./register-pwa", () => ({ registerOffline }));
vi.mock("../state/outbox-upload", () => ({ startOutbox }));
beforeEach(() => {
  vi.resetModules();
  boardSync.mockReset();
  startOutbox.mockReset();
  vi.doMock("../state/board-sync", () => {
    boardSync();
    return {};
  });
  registerOffline.mockReset().mockResolvedValue(undefined);
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  vi.stubGlobal("window", new EventTarget());
  vi.stubGlobal(
    "document",
    Object.assign(new EventTarget(), {
      documentElement: { dataset: {} },
      querySelector: () => null,
    }),
  );
  vi.stubGlobal("matchMedia", () => ({ matches: false }));
  vi.stubGlobal("navigator", { onLine: true });
});
afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

it("captures an early install prompt and starts registration without waiting for a board", async () => {
  await import("./page-services");
  const prompt = vi.fn(async () => {});
  const event = Object.assign(new Event("beforeinstallprompt", { cancelable: true }), {
    prompt,
    userChoice: Promise.resolve({ outcome: "accepted" }),
  });
  window.dispatchEvent(event);
  const store = await import("../state/pwa-events");
  expect(event.defaultPrevented).toBe(true);
  expect(store.isInstallReady()).toBe(true);
  await vi.runAllTimersAsync();
  await vi.dynamicImportSettled();
  expect(registerOffline).toHaveBeenCalledOnce();
  expect(boardSync).toHaveBeenCalledOnce();
  expect(startOutbox).toHaveBeenCalledOnce();
  await store.installApp();
  expect(prompt).toHaveBeenCalledOnce();
  expect(store.isInstallReady()).toBe(false);
});

it("reports denied storage when offline support cannot start", async () => {
  registerOffline.mockRejectedValueOnce(new Error("Storage denied"));
  const failed = vi.fn();
  document.addEventListener("cogore:offline-unavailable", failed);
  await import("./page-services");
  await vi.runAllTimersAsync();
  await vi.dynamicImportSettled();
  expect(registerOffline).toHaveBeenCalledOnce();
  expect(boardSync).toHaveBeenCalledOnce();
  expect(startOutbox).toHaveBeenCalledOnce();
  expect(failed).toHaveBeenCalledOnce();
});

it("keeps the separate Reload action hidden until a service fails and hides it after recovery", async () => {
  const notice = { hidden: false };
  const reload = Object.assign(new EventTarget(), { hidden: false });
  document.querySelector = vi.fn((selector: string) =>
    selector === "[data-service-notice]" ? notice : reload,
  ) as typeof document.querySelector;
  await import("./page-services");
  expect(notice.hidden).toBe(true);
  expect(reload.hidden).toBe(true);
  const { serviceFailed } = await import("./service-failures");
  serviceFailed("offline", true);
  expect(notice.hidden).toBe(false);
  expect(reload.hidden).toBe(false);
  serviceFailed("offline", false);
  expect(notice.hidden).toBe(true);
  expect(reload.hidden).toBe(true);
});
