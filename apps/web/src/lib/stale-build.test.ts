import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { isOutdated, watchStaleBuilds } from "./stale-build";

const store = new Map<string, string>();
beforeEach(() => {
  store.clear();
  vi.useFakeTimers({ now: 1_000_000 });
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

function open(outdated: () => Promise<boolean>, dialog: unknown = null) {
  const reload = vi.fn();
  const page = Object.assign(new EventTarget(), {
    document: { querySelector: () => dialog },
    location: { reload },
  });
  watchStaleBuilds(page as unknown as Window, outdated);
  const fail = async () => {
    page.dispatchEvent(new Event("vite:preloadError", { cancelable: true }));
    await vi.advanceTimersByTimeAsync(0);
  };
  return { page, reload, fail };
}

it("opens a page of an old build again, but not in a loop", async () => {
  const { reload, fail } = open(async () => true);
  await fail();
  await fail();
  expect(reload).toHaveBeenCalledTimes(1);
  vi.advanceTimersByTime(60_000);
  await fail();
  expect(reload).toHaveBeenCalledTimes(2);
});

it("keeps a page of the present build when a navigation or the network stops a part", async () => {
  const { reload, fail } = open(async () => false);
  await fail();
  const broken = open(() => Promise.reject(new TypeError("offline")));
  await broken.fail();
  expect(reload).not.toHaveBeenCalled();
  expect(broken.reload).not.toHaveBeenCalled();
  // The one reload stays available for a real update.
  expect(store.size).toBe(0);
});

it("never reloads over a navigation, and recovers when the page stayed", async () => {
  const { page, reload, fail } = open(async () => true);
  page.dispatchEvent(new Event("beforeunload"));
  await fail();
  expect(reload).not.toHaveBeenCalled();
  vi.advanceTimersByTime(10_000);
  await fail();
  expect(reload).toHaveBeenCalledOnce();
});

it("stays with no connection, with no storage and during a sign-in", async () => {
  const signIn = open(async () => true, {});
  await signIn.fail();
  expect(signIn.reload).not.toHaveBeenCalled();
  const { reload, fail } = open(async () => true);
  vi.stubGlobal("navigator", { onLine: false });
  await fail();
  vi.stubGlobal("navigator", { onLine: true });
  vi.stubGlobal("sessionStorage", undefined);
  await fail();
  expect(reload).not.toHaveBeenCalled();
});

it("compares the build files that the page names with the newest copy", async () => {
  const element = (attributes: Record<string, string>, text = "") => ({
    getAttribute: (name: string) => attributes[name] ?? null,
    matches: () => text !== "",
    textContent: text,
  });
  const page = (html: string, status = 200) =>
    ({
      document: {
        querySelectorAll: () => [
          element({ src: "/_astro/Root.a1-B_.js" }),
          element({
            "component-url": "/_astro/Play.c2.js",
            "renderer-url": "/_astro/client.d3.js",
          }),
          element({}, 'import"/_astro/inline.e4.js";'),
        ],
      },
      location: { pathname: "/play/signal-01" },
      fetch: vi.fn(async () => new Response(html, { status })),
    }) as unknown as Window;
  const same =
    '<script src="/_astro/Root.a1-B_.js"></script><astro-island component-url="/_astro/Play.c2.js" renderer-url="/_astro/client.d3.js"></astro-island><script type="module">import"/_astro/inline.e4.js";</script>';
  expect(await isOutdated(page(same))).toBe(false);
  expect(await isOutdated(page(same.replace("Play.c2", "Play.f5")))).toBe(true);
  expect(await isOutdated(page(same.replace("inline.e4", "inline.f5")))).toBe(true);
  expect(await isOutdated(page("", 404))).toBe(false);
});
