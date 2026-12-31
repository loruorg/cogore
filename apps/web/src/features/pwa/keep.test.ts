import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { RUNTIME_CACHE } from "../../sw-routes";
import { pageClosure, pageItems, scriptAssets } from "./assets";
import { fetchAhead, mayFetchAhead } from "./background";
import {
  checkSavedPages,
  completeOpenPage,
  laterSteps,
  levelsAhead,
  linkedPages,
  newestPage,
  pathSaved,
  savedPage,
  savePage,
  savePath,
} from "./keep";
import { fill, savedText } from "./save-offline";

const origin = "https://site.example";
/** The part of the Cache API that the code uses. Keys are absolute, as in a browser. */
class FakeCache {
  map = new Map<string, Response>();
  key = (value: RequestInfo | URL) =>
    new URL(value instanceof Request ? value.url : String(value), origin).href;
  match = async (value: RequestInfo | URL) => this.map.get(this.key(value))?.clone();
  put = async (value: RequestInfo | URL, response: Response) =>
    void this.map.set(this.key(value), response);
  delete = async (value: RequestInfo | URL) => this.map.delete(this.key(value));
  keys = async () => [...this.map.keys()].map((url) => new Request(url));
}
let stores: Map<string, FakeCache>;
let site: Map<string, string>;
let asked: string[];
const store = (name: string) => {
  const cache = stores.get(name) ?? new FakeCache();
  stores.set(name, cache);
  return cache;
};
const paths = (name: string) => [...store(name).map.keys()].map((url) => new URL(url).pathname);
const page = (body: string, script = "app.js") =>
  `<script type="module" src="/_astro/${script}"></script>${body}`;

beforeEach(() => {
  stores = new Map();
  asked = [];
  site = new Map([
    ["/", page("home")],
    ["/_astro/app.js", 'import"./part.js";import(`./lazy.js`)'],
    ["/_astro/part.js", "1"],
    ["/_astro/lazy.js", "2"],
  ]);
  vi.stubGlobal("caches", { open: async (name: string) => store(name) });
  vi.stubGlobal("fetch", async (path: string) => {
    asked.push(path);
    const body = site.get(path);
    if (body === undefined) return new Response("", { status: 404 });
    if (body === "down") throw new TypeError("Failed to fetch");
    const type = path.startsWith("/_astro/") ? "text/javascript" : "text/html";
    return new Response(body, {
      headers: { "content-type": type, "content-security-policy": "default-src 'self'" },
    });
  });
});
afterEach(() => vi.unstubAllGlobals());

it("reads the files of a built script and leaves out what only some pages need", () => {
  const code =
    'const d=(i,m=d,x=(m.f||(m.f=["_astro/live.a.js","_astro/lab.css","_astro/live.b.js"])))=>i;' +
    'import{a}from"./core.js";import"./side.js";new Worker(new URL(`/_astro/worker.js`,``+import.meta.url));' +
    'var labs={"./adam/live.ts":()=>e(()=>import(`./live.a.js`),__vite__mapDeps([0,1])),"./beam/live.ts":()=>e(()=>import(`./live.b.js`),__vite__mapDeps([2]))};' +
    "import(`./fr.x1.js`);import(`./scene-live.z.js`);import(`./sheet.js`)";
  expect(scriptAssets(code, new Set(["adam"])).sort()).toEqual(
    ["core.js", "lab.css", "live.a.js", "sheet.js", "side.js", "worker.js"].sort(),
  );
  expect(scriptAssets(code, new Set(["beam"]))).toContain("live.b.js");
  expect(scriptAssets(code, new Set(["beam"]))).not.toContain("live.a.js");
});

it("finds static imports around a large inline module without matching other strings", () => {
  const code = [
    'import"./first.js";',
    `const text = "${"x".repeat(300_000)}";`,
    'const path = "./unused.js";',
    'export { last } from\n  "./last.js";',
    "import './side.css';",
    'const noise = `transformfrom"./false.js"`;',
    'import("./lazy.js");',
  ].join("");
  expect(scriptAssets(code, new Set())).toEqual(["first.js", "last.js", "side.css", "lazy.js"]);
});

it("saves simulator loaders on opened levels and leaves the WASM to the worker", async () => {
  const files: Record<string, string> = {
    "worker.js": 'import("./path-play-builds.a.js");import("./cogore_sim_ext_wasm-b.js")',
    "cogore_sim_ext_wasm-b.js": 'new URL("/_astro/cogore_sim_ext_wasm_bg-a.wasm",import.meta.url)',
  };
  const assets = (path: string) =>
    pageClosure('<script src="/_astro/worker.js"></script>', path, async (file) => files[file]);
  expect(await assets("/")).toEqual(["worker.js"]);
  for (const path of ["/play/light-01", "/fr/c/work-queue"])
    expect((await assets(path)).sort()).toEqual([
      "cogore_sim_ext_wasm-b.js",
      "path-play-builds.a.js",
      "worker.js",
    ]);
});

it("includes the labs inside a page", () => {
  expect([...pageItems("/lessons/adamw", '<div data-lab="loss-curve"></div>')]).toEqual([
    "adamw",
    "loss-curve",
  ]);
});

it("follows styles and scripts to the end, and survives a cycle", async () => {
  const files: Record<string, string> = {
    "a.css":
      "@font-face{src:url(/_astro/geist-latin.x.woff2)}@font-face{src:url(/_astro/geist-cyrillic.x.woff2)}",
    "a.js": 'import"./b.js"',
    "b.js": 'import"./a.js"',
  };
  const found = await pageClosure(
    '<link href="/_astro/a.css"><script src="/_astro/a.js"></script>',
    "",
    async (file) => files[file],
  );
  expect(found.sort()).toEqual(["a.css", "a.js", "b.js", "geist-latin.x.woff2"]);
});

it("bounds parallel script reads without dropping imports", async () => {
  const files = Array.from({ length: 18 }, (_, index) => `bundle-${index}.js`);
  const html = files.map((file) => page("", file)).join("");
  let peak = 0;
  let active = 0;
  const found = await pageClosure(html, "/", async (file) => {
    peak = Math.max(peak, ++active);
    await Promise.resolve();
    active--;
    return file === "shared.js" ? "" : 'import"./shared.js"';
  });
  expect(found).toEqual([...files, "shared.js"]);
  expect(peak).toBeLessThanOrEqual(6);
  expect(peak).toBeGreaterThan(1);
});

it("saves a page with its code and its security headers", async () => {
  await savePage("/", { kept: true });
  const saved = await savedPage("/");
  expect(await saved?.text()).toContain("home");
  expect(saved?.headers.get("content-security-policy")).toBe("default-src 'self'");
  expect(paths(RUNTIME_CACHE.assets).sort()).toEqual([
    "/_astro/app.js",
    "/_astro/lazy.js",
    "/_astro/part.js",
  ]);
});

it("retries only the interrupted build file before publishing the page", async () => {
  const cache = store(RUNTIME_CACHE.assets);
  const put = cache.put;
  let interrupted = false;
  cache.put = async (key, response) => {
    if (key === "/_astro/part.js" && !interrupted) {
      interrupted = true;
      throw new DOMException("Connection closed", "NetworkError");
    }
    await put(key, response);
  };
  await savePage("/");
  expect(asked.filter((file) => file === "/_astro/part.js")).toHaveLength(2);
  expect(asked.filter((file) => file === "/_astro/app.js")).toHaveLength(1);
  expect((await savedPage("/"))?.headers.get("x-cogore-complete")).toBe("1");
});

it("fills a missed navigation once and never stores a private or live page", async () => {
  site.set("/map", page("map"));
  await completeOpenPage("/map/");
  expect(await (await savedPage("/map"))?.text()).toContain("map");
  const before = [...asked];
  await completeOpenPage("/map");
  await completeOpenPage("/u/private");
  await completeOpenPage("/daily");
  expect(asked).toEqual(before);
});

it("never serves a first visit that failed to save its scripts", async () => {
  site.set("/_astro/part.js", "down");
  await expect(savePage("/")).rejects.toThrow("Failed to fetch");
  expect(await savedPage("/")).toBeUndefined();
  expect(asked.filter((file) => file === "/_astro/part.js")).toHaveLength(2);
  site.set("/_astro/part.js", "restored");
  await savePage("/");
  expect((await savedPage("/"))?.headers.get("x-cogore-complete")).toBe("1");
});

it("downloads each file once and checks each cached file once on refresh", async () => {
  site.set("/", `${page("home")}<link href="/_astro/theme.css">`);
  site.set("/_astro/theme.css", 'url("/_astro/font.woff2")');
  site.set("/_astro/font.woff2", "font");
  await savePage("/", { kept: true });
  expect(paths(RUNTIME_CACHE.assets)).toHaveLength(5);
  const match = vi.spyOn(store(RUNTIME_CACHE.assets), "match");
  await savePage("/", { kept: true });
  expect(match).toHaveBeenCalledTimes(5);
  expect(paths(RUNTIME_CACHE.assets)).toHaveLength(5);
  expect(asked.filter((path) => path.startsWith("/_astro/"))).toHaveLength(5);
});

it("keeps the old page when a file of the new one fails", async () => {
  await savePage("/", { kept: true });
  site.set("/", page("next", "next.js")).set("/_astro/next.js", "down");
  await expect(savePage("/")).rejects.toThrow("Failed to fetch");
  expect(await (await savedPage("/"))?.text()).toContain("home");
  site.set("/_astro/next.js", "3");
  await savePage("/");
  expect(await (await savedPage("/"))?.text()).toContain("next");
});

it("shows a new version at once and the saved copy only without an answer", async () => {
  vi.useFakeTimers();
  const text = async (page: Promise<Response>) => (await page).text();
  const saved = () => new Response("old");
  const answer = (body: string, status = 200) => Promise.resolve(new Response(body, { status }));
  expect(await text(newestPage(answer("new"), saved(), false))).toBe("new");
  expect(await text(newestPage(answer("gone", 404), saved(), false))).toBe("gone");
  expect(await text(newestPage(answer("down", 503), saved(), false))).toBe("old");
  expect(await text(newestPage(Promise.reject(new Error("offline")), saved(), false))).toBe("old");
  const slow = () =>
    new Promise<Response>((resolve) => setTimeout(() => resolve(new Response("new")), 5000));
  const [visit, refresh] = [
    text(newestPage(slow(), saved(), false)),
    text(newestPage(slow(), saved(), true)),
  ];
  await vi.advanceTimersByTimeAsync(5000);
  expect([await visit, await refresh]).toEqual(["old", "new"]);
  vi.useRealTimers();
});

it("never saves an error page or a live page", async () => {
  await expect(savePage("/missing")).rejects.toThrow("404");
  site.set("/daily", page("today"));
  await expect(savePage("/daily")).rejects.toThrow("never saved");
});

it("finds saved pages that lost their code", async () => {
  await store(RUNTIME_CACHE.read).put("/about", new Response(page("about", "gone.js")));
  await savePage("/", { kept: true });
  const checked = await checkSavedPages({ waiting: null });
  expect(checked?.broken).toEqual([`${origin}/about`]);
  expect(checked?.needed.has("/_astro/lazy.js")).toBe(true);
});

it("discards a partial cache scan when a new worker starts waiting", async () => {
  const cache = store(RUNTIME_CACHE.read);
  await cache.put("/about", new Response(page("about")));
  await cache.put("/map", new Response(page("map")));
  const registration = { waiting: null };
  const match = cache.match;
  const read = vi.spyOn(cache, "match").mockImplementation(async (key) => {
    Object.assign(registration, { waiting: new EventTarget() });
    return match(key);
  });
  expect(await checkSavedPages(registration)).toBeUndefined();
  expect(read).toHaveBeenCalledOnce();
});

it("leaves background page saves to the waiting update", async () => {
  vi.useFakeTimers();
  vi.stubGlobal("location", { pathname: "/" });
  vi.stubGlobal("navigator", { onLine: true });
  vi.stubGlobal("addEventListener", vi.fn());
  const registration = { waiting: null };
  try {
    const started = fetchAhead(registration);
    Object.assign(registration, { waiting: new EventTarget() });
    await vi.advanceTimersByTimeAsync(5000);
    await started;
    expect(asked).toEqual([]);
  } finally {
    vi.useRealTimers();
  }
});

it("fetches ahead in small steps and skips what a build does not have", async () => {
  site.set("/map", page('<a href="/play/signal-02">2</a>')).set("/paths", page("paths"));
  for (const step of await laterSteps()) await step();
  expect(paths(RUNTIME_CACHE.kept).sort()).toEqual(["/map", "/paths"]);
  asked = [];
  for (const step of await laterSteps()) await step();
  expect(asked).not.toContain("/map");
  expect(asked).not.toContain("/_astro/app.js");
});

it("fetches the next levels after the last one that was opened", () => {
  const order = Array.from({ length: 30 }, (_, i) => `/play/a-${i}`);
  expect(levelsAhead(order, [])).toEqual([]);
  expect(levelsAhead(order, ["/play/other"])).toEqual([]);
  expect(levelsAhead(order, ["/play/a-0", "/play/a-3"])).toEqual(order.slice(4, 14));
});

it("saves a whole path and counts the levels that need one visit", async () => {
  site
    .set(
      "/paths/one",
      page('<a href="/lessons/adam">a</a><a href="/play/lab-1">b</a><a href="/play/web-1#x">c</a>'),
    )
    .set("/paths/one/test", page("test"))
    .set("/lessons/adam", page("lesson"))
    .set("/play/lab-1", page("{&quot;pathPolicy&quot;:[0,{&quot;x"))
    .set("/play/web-1", page("level"))
    .set("/review", page("review"))
    .set("/paths", page("paths"))
    .set("/study/graph.json", JSON.stringify({ lessons: [{ id: "adam", track: "train" }] }))
    .set("/study/cards/train.json", "{}")
    .set("/study/questions/train.json", "{}");
  const seen: number[] = [];
  const result = await savePath("one", new AbortController().signal, ({ done, total }) =>
    seen.push(done / total),
  );
  expect(seen.at(-1)).toBe(1);
  expect(result.firstVisit).toBe(1);
  expect(await pathSaved("one")).toEqual(result);
  expect(paths(RUNTIME_CACHE.kept)).toEqual(
    expect.arrayContaining(["/paths/one", "/paths/one/test", "/lessons/adam", "/play/web-1"]),
  );
  expect(paths(RUNTIME_CACHE.kept)).not.toContain("/play/lab-1");
  expect(paths(RUNTIME_CACHE.study)).toEqual(
    expect.arrayContaining(["/study/cards/train.json", "/study/questions/train.json"]),
  );
});

it("keeps the steps and both tests when saving a path through a course", async () => {
  site
    .set("/paths/role", page('<a href="/courses/math">Math</a>'))
    .set("/paths/role/test", page("test"))
    .set("/courses/math", page('<a href="/lessons/logs">Logs</a>'))
    .set("/courses/math/test", page("skip"))
    .set("/courses/math/proof", page("proof"))
    .set("/lessons/logs", page("logs"))
    .set("/study/graph.json", JSON.stringify({ lessons: [{ id: "logs", track: "math" }] }))
    .set("/study/questions/math.json", "{}");
  const result = await savePath("role", new AbortController().signal, () => {});
  expect(result.done).toBe(result.total);
  expect(paths(RUNTIME_CACHE.kept)).toEqual(
    expect.arrayContaining([
      "/courses/math",
      "/courses/math/test",
      "/courses/math/proof",
      "/lessons/logs",
    ]),
  );
  expect(paths(RUNTIME_CACHE.study)).toContain("/study/questions/math.json");
  await savePath("math", new AbortController().signal, () => {}, true);
  expect(await pathSaved("math")).toBeDefined();
});

it("does not call a path saved after a failure or a stop", async () => {
  site.set("/paths/one", page('<a href="/lessons/adam">a</a>')).set("/lessons/adam", "down");
  const run = (signal: AbortSignal) => savePath("one", signal, () => {});
  await expect(run(new AbortController().signal)).rejects.toThrow();
  await expect(run(AbortSignal.abort())).rejects.toThrow();
  await expect(savePath("../x", AbortSignal.abort(), () => {})).rejects.toThrow("not valid");
  expect(await pathSaved("one")).toBeUndefined();
});

it("reads only the item links of a page", () => {
  const html =
    '<a href="/lessons/a-b?x=1"></a><a href="/lessons"></a><a href="/blog/c"></a><a href="/lessons/a-b"></a>';
  expect(linkedPages(html, ["lessons"])).toEqual(["/lessons/a-b"]);
});

it("fetches ahead only on a line that is free to use", () => {
  expect(mayFetchAhead({ type: "wifi", effectiveType: "4g" }, true)).toBe(true);
  expect(mayFetchAhead({ effectiveType: "4g" }, false)).toBe(true);
  expect(mayFetchAhead(undefined, false)).toBe(true);
  expect(mayFetchAhead(undefined, true)).toBe(false);
  expect(mayFetchAhead({ type: "cellular", effectiveType: "4g" }, true)).toBe(false);
  expect(mayFetchAhead({ type: "wifi", saveData: true }, false)).toBe(false);
  expect(mayFetchAhead({ effectiveType: "3g" }, false)).toBe(false);
});

it("writes the state of a save in words", () => {
  const words = {
    save: "",
    stop: "",
    saving: "",
    saved: "Saved.",
    firstVisit: "Open {count} first.",
    failed: "",
  };
  expect(savedText(words, { done: 2, total: 2, firstVisit: 0 })).toBe("Saved.");
  expect(savedText(words, { done: 2, total: 2, firstVisit: 8 })).toBe("Saved. Open 8 first.");
  expect(fill("{done} of {total}", { done: 1, total: 2 })).toBe("1 of 2");
});
