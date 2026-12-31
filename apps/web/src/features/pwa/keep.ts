import {
  EARLY_PAGES,
  LEVELS_AHEAD,
  openedFiles,
  pageCache,
  pageKey,
  RUNTIME_CACHE,
  STUDY_FILES,
} from "../../sw-routes";
import { ASSET_FOLDER, pageClosure } from "./assets";

/**
 * Saves pages for offline use, with every build file that they need. The service worker and
 * the page share it. A page is marked complete only after all its files are saved, so a
 * saved page never opens without its code.
 */
const COMPLETE = "x-cogore-complete";
const SAVED_AT = "x-cogore-saved";
const REFRESH_AFTER = 7 * 86_400_000;

/** Low priority: what the visitor opens now always goes first. */
const later: RequestInit = { credentials: "same-origin", priority: "low" };

/** The saved copy of a page, whatever its query. */
export async function savedPage(path: string): Promise<Response | undefined> {
  const names = [RUNTIME_CACHE.kept, pageCache(path)];
  for (const name of names) {
    if (!name) continue;
    const page = await (await caches.open(name)).match(path, { ignoreVary: true });
    if (page) return page;
  }
  return undefined;
}
/** How long a page waits for the network when a copy is saved. A refresh asks for the new page. */
const PAGE_WAIT_MS = 3000;
const REFRESH_WAIT_MS = 15_000;

/**
 * The page from the network, so one load shows a new version. The saved copy answers only when
 * there is no connection, the server fails or the line is too slow.
 */
export function newestPage(
  network: Promise<Response>,
  saved: Response,
  refresh: boolean,
): Promise<Response> {
  return Promise.race([
    network.then(
      (response) => (response.status >= 500 ? saved : response),
      () => saved,
    ),
    new Promise<Response>((resolve) =>
      setTimeout(() => resolve(saved), refresh ? REFRESH_WAIT_MS : PAGE_WAIT_MS),
    ),
  ]);
}
const isComplete = (page: Response | undefined): page is Response =>
  page?.headers.has(COMPLETE) === true;

/** Save each build file once. Resolve imports from the cached bytes. */
async function saveAssets(html: string, path: string) {
  const cache = await caches.open(RUNTIME_CACHE.assets);
  const saved = new Set<string>();
  const load = async (file: string, read: boolean) => {
    const url = ASSET_FOLDER + file;
    const existing = await cache.match(url, { ignoreVary: true });
    if (existing) return read ? existing.text() : undefined;
    const response = await fetch(url, later);
    if (response.status === 404) return undefined;
    if (!response.ok) throw new Error(`Could not save ${url}: ${response.status}`);
    await cache.put(url, response);
    if (!read) return undefined;
    const stored = await cache.match(url, { ignoreVary: true });
    if (!stored) throw new Error(`Could not read the saved asset ${url}. Retry the save.`);
    return stored.text();
  };
  const save = async (file: string, read = false) => {
    saved.add(file);
    try {
      return await load(file, read);
    } catch (error) {
      // A connection can close during the fetch or while the cache reads the body.
      // Retry only the interrupted file. HTTP and storage errors still fail the save.
      if (
        !(error instanceof TypeError) &&
        !(error instanceof DOMException && ["AbortError", "NetworkError"].includes(error.name))
      )
        throw error;
      return load(file, read);
    }
  };
  const files = await pageClosure(html, path, (file) => save(file, true));
  for (const file of files) if (!saved.has(file)) await save(file);
}
/** Save the page with its files. `response` is a copy of the answer that the visitor gets. */
export async function savePage(
  path: string,
  options: { response?: Response; kept?: boolean } = {},
): Promise<string> {
  const response = options.response ?? (await fetch(path, later));
  const type = response.headers.get("content-type") ?? "";
  if (!response.ok || !type.startsWith("text/html"))
    throw new Error(`Could not save ${path}: ${response.status} ${type}`);
  const html = await response.text();
  const kept = await caches.open(RUNTIME_CACHE.kept);
  const inKept = Boolean(await kept.match(path, { ignoreVary: true }));
  const name = options.kept || inKept ? RUNTIME_CACHE.kept : pageCache(path);
  if (!name) throw new Error(`The page ${path} is never saved.`);
  const before = await savedPage(path);
  // Publish the HTML last. A concurrent cleanup can remove a partial page as broken.
  if (!isComplete(before) || (await before.text()) !== html || options.kept)
    await saveAssets(html, path);
  // Keep the security headers. The body is no longer compressed.
  const headers = new Headers(response.headers);
  for (const header of ["content-encoding", "content-length"]) headers.delete(header);
  headers.set(SAVED_AT, String(Date.now()));
  headers.set(COMPLETE, "1");
  await (await caches.open(name)).put(path, new Response(html, { headers }));
  return html;
}

/** Save a page that the visitor opened, and the large files that it reads. */
export async function saveOpenPage(path: string, response?: Response): Promise<void> {
  await savePage(path, response ? { response } : {});
  for (const file of openedFiles(path)) await saveFile(file, RUNTIME_CACHE.content);
}

/** A tab can open during installation, after the worker listed the open pages. */
export async function completeOpenPage(pathname: string): Promise<void> {
  const path = pageKey(pathname);
  if (pageCache(path) && !isComplete(await savedPage(path))) await saveOpenPage(path);
}

/** Is a complete copy saved, and is it recent? */
async function isFresh(path: string): Promise<boolean> {
  const page = await (await caches.open(RUNTIME_CACHE.kept)).match(path, { ignoreVary: true });
  return isComplete(page) && Date.now() - Number(page.headers.get(SAVED_AT) ?? 0) < REFRESH_AFTER;
}
async function saveFile(path: string, name: string = RUNTIME_CACHE.study): Promise<void> {
  const cache = await caches.open(name);
  if (await cache.match(path, { ignoreVary: true })) return;
  const response = await fetch(path, later);
  if (response.ok) await cache.put(path, response);
  else if (response.status !== 404) throw new Error(`Could not save ${path}: ${response.status}`);
}

/** The addresses of single items (lessons, labs, levels and others) that a page links to. */
export function linkedPages(html: string, kinds: readonly string[]): string[] {
  const found = html.matchAll(/href="(\/([a-z]+)\/[a-z0-9]+(?:-[a-z0-9]+)*)(?:[?#][^"]*)?"/gu);
  const pages = [...found].flatMap(([, path = "", kind = ""]) =>
    kinds.includes(kind) ? path : [],
  );
  return [...new Set(pages)];
}

/**
 * A lab level reads its own engine and content pack, about 1 MB, which the level loads and
 * checks when it is opened. The page alone would not run offline.
 */
const needsFirstVisit = (html: string) => /pathPolicy&quot;:\[0,\{/u.test(html);

/** The levels to save ahead of a player: the next ones after the last level that was opened. */
export function levelsAhead(order: readonly string[], opened: readonly string[]): string[] {
  const last = Math.max(-1, ...opened.map((path) => order.indexOf(path)));
  return last < 0 ? [] : order.slice(last + 1, last + 1 + LEVELS_AHEAD);
}

/** The small steps that are still to do on a good line, in order. */
export async function laterSteps(): Promise<(() => Promise<unknown>)[]> {
  const steps: (() => Promise<unknown>)[] = [];
  const add = async (path: string) => {
    if (await isFresh(path)) return;
    steps.push(async () => {
      const response = await fetch(path, later);
      // A page that this build does not have is not a failure.
      if (response.status === 404 || needsFirstVisit(await response.clone().text())) return;
      await savePage(path, { response, kept: true });
    });
  };
  for (const path of EARLY_PAGES) await add(path);
  for (const path of STUDY_FILES) steps.push(() => saveFile(path));
  const map = await savedPage("/map");
  if (map) {
    const order = linkedPages(await map.text(), ["play"]);
    const pages = await (await caches.open(RUNTIME_CACHE.pages)).keys();
    const opened = pages.map((request) => new URL(request.url).pathname);
    for (const path of levelsAhead(order, opened)) await add(path);
  }
  return steps;
}

export interface PathProgress {
  done: number;
  total: number;
  /** Lab levels that open offline only after one visit. */
  firstVisit: number;
}
const savedMark = (id: string) => `/study/saved/curriculum/${id}`;
const STEP_KINDS = ["lessons", "labs", "interview", "workshops", "code", "play"] as const;

/** Save a whole path: its page, each step, and the questions and cards of its tracks. */
export async function savePath(
  id: string,
  signal: AbortSignal,
  progress: (state: PathProgress) => void,
  course = false,
): Promise<PathProgress> {
  if (!/^[a-z0-9]+(?:-[a-z0-9]+)*$/u.test(id)) throw new Error("The path ID is not valid.");
  const home = `/${course ? "courses" : "paths"}/${id}`;
  const html = await savePage(home, { kept: true });
  const courses = course ? [home] : linkedPages(html, ["courses"]);
  const pages = new Set([
    ...linkedPages(html, STEP_KINDS),
    `${home}/test`,
    "/review",
    "/practice",
    "/paths",
    "/courses",
  ]);
  for (const address of courses) {
    signal.throwIfAborted();
    if (!course) {
      const trail = await savePage(address, { kept: true });
      for (const page of linkedPages(trail, STEP_KINDS)) pages.add(page);
    }
    pages.add(`${address}/test`);
    pages.add(`${address}/proof`);
  }
  const selected = [...pages];
  const files = [...STUDY_FILES, ...(await trackFiles(selected))];
  const saved = 1 + (course ? 0 : courses.length);
  const total = selected.length + files.length + saved;
  let done = saved,
    firstVisit = 0;
  progress({ done, total, firstVisit });
  const jobs = [
    ...files.map((path) => () => saveFile(path)),
    ...selected.map((path) => async () => {
      if (!(await isFresh(path))) {
        const response = await fetch(path, later);
        if (path.startsWith("/play/") && needsFirstVisit(await response.clone().text())) {
          if (!isComplete(await savedPage(path))) firstVisit++;
          return;
        }
        // The new pages of a later build are not in an older one.
        if (response.status === 404 && EARLY_PAGES.includes(path)) return;
        await savePage(path, { response, kept: true });
      }
      if (path.startsWith("/workshops/")) await saveFile(`${path}.py`);
    }),
  ];
  // Three at a time leaves room for the page that the visitor reads.
  await Promise.all(
    Array.from({ length: 3 }, async () => {
      for (let job = jobs.shift(); job; job = jobs.shift()) {
        signal.throwIfAborted();
        await job();
        progress({ done: ++done, total, firstVisit });
      }
    }),
  );
  const result = { done, total, firstVisit };
  await (await caches.open(RUNTIME_CACHE.study)).put(savedMark(id), Response.json(result));
  return result;
}
/** The question and card files of the tracks that the lessons of a path belong to. */
async function trackFiles(pages: readonly string[]): Promise<string[]> {
  await saveFile("/study/graph.json");
  const saved = await (await caches.open(RUNTIME_CACHE.study)).match("/study/graph.json");
  const graph = (await saved?.json()) as { lessons: { id: string; track: string }[] } | undefined;
  const wanted = new Set(pages);
  const tracks = new Set(
    graph?.lessons.filter((item) => wanted.has(`/lessons/${item.id}`)).map((item) => item.track),
  );
  return [...tracks].flatMap((track) => [
    `/study/cards/${track}.json`,
    `/study/questions/${track}.json`,
  ]);
}
/** The result of the last finished save of a path on this device. */
export async function pathSaved(id: string): Promise<PathProgress | undefined> {
  const saved = await (await caches.open(RUNTIME_CACHE.study)).match(savedMark(id));
  return (await saved?.json()) as PathProgress | undefined;
}

/** The files that saved pages still need, and saved pages that lost a file. */
export async function checkSavedPages(
  registration: Pick<ServiceWorkerRegistration, "waiting">,
): Promise<{ needed: Set<string>; broken: string[] } | undefined> {
  const assets = await caches.open(RUNTIME_CACHE.assets);
  const held = new Set((await assets.keys()).map((key) => new URL(key.url).pathname));
  const needed = new Set<string>();
  const broken: string[] = [];
  for (const name of [RUNTIME_CACHE.kept, RUNTIME_CACHE.read, RUNTIME_CACHE.pages]) {
    const cache = await caches.open(name);
    for (const key of await cache.keys()) {
      // A partial list must never remove files that the new worker has saved.
      if (registration.waiting) return;
      const page = await cache.match(key, { ignoreVary: true });
      if (!page) continue;
      const path = pageKey(new URL(key.url).pathname);
      let whole = true;
      const files = await pageClosure(await page.text(), path, async (file) => {
        const saved = await assets.match(ASSET_FOLDER + file, { ignoreVary: true });
        return saved?.text();
      });
      for (const file of files) {
        needed.add(ASSET_FOLDER + file);
        if (!held.has(ASSET_FOLDER + file) && file.endsWith(".js")) whole = false;
      }
      if (!whole && !isComplete(page)) broken.push(key.url);
    }
  }
  return { needed, broken };
}
