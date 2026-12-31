import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { reopenStalePage, watchStaleBuilds } from "./stale-build";

const store = new Map<string, string>();
beforeEach(() => {
  store.clear();
  vi.stubGlobal("navigator", { onLine: true });
  vi.stubGlobal("sessionStorage", {
    getItem: (key: string) => store.get(key) ?? null,
    setItem: (key: string, value: string) => store.set(key, value),
  });
});
afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});
const failure = () => new Event("vite:preloadError", { cancelable: true });

it("opens a page of an old build again, but not in a loop", () => {
  vi.useFakeTimers({ now: 1_000_000 });
  const reload = vi.fn(),
    first = failure(),
    second = failure();
  reopenStalePage(first, reload);
  reopenStalePage(second, reload);
  expect(reload).toHaveBeenCalledTimes(1);
  expect([first.defaultPrevented, second.defaultPrevented]).toEqual([true, false]);
  vi.advanceTimersByTime(60_000);
  reopenStalePage(failure(), reload);
  expect(reload).toHaveBeenCalledTimes(2);
});
it("stays when there is no connection or no storage", () => {
  const reload = vi.fn();
  vi.stubGlobal("navigator", { onLine: false });
  reopenStalePage(failure(), reload);
  vi.stubGlobal("navigator", { onLine: true });
  vi.stubGlobal("sessionStorage", undefined);
  reopenStalePage(failure(), reload);
  expect(reload).not.toHaveBeenCalled();
});

it("does not interrupt navigation when a module load stops on the old page", () => {
  const page = Object.assign(new EventTarget(), {
    document: { querySelector: vi.fn(() => null) },
    requestAnimationFrame: vi.fn(() => 42),
    cancelAnimationFrame: vi.fn(),
  });
  watchStaleBuilds(page as unknown as Window);
  page.dispatchEvent(failure());
  page.dispatchEvent(new Event("pagehide"));
  expect(page.cancelAnimationFrame).toHaveBeenCalledWith(42);
});
