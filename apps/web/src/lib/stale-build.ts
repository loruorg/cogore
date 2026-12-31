const LAST = "cogore:reloaded";
const PAUSE_MS = 60_000;
/** A page that starts to leave has this long to go. After that it stayed, for example for a download. */
const LEAVE_MS = 10_000;

const buildFiles = (text: string) => new Set(text.match(/\/_astro\/[\w.-]+/gu) ?? []);

/** The build files that the open page started with. */
function openedFiles(document: Document) {
  const names = [...document.querySelectorAll("script, astro-island")].flatMap((element) => [
    element.getAttribute("src"),
    element.getAttribute("component-url"),
    element.getAttribute("renderer-url"),
    element.matches("script[type=module]") ? element.textContent : null,
  ]);
  return buildFiles(names.join(" "));
}

/**
 * Does the site have a newer build of this page? File names hold a hash, and a page names the
 * files that load all others, so a change in any part changes one of the names.
 */
export async function isOutdated(page: Window): Promise<boolean> {
  const response = await page.fetch(page.location.pathname, { cache: "no-store" });
  if (!response.ok) return false;
  const newest = buildFiles(await response.text());
  return [...openedFiles(page.document)].some((file) => !newest.has(file));
}

/** One time only: a reload that does not help must not repeat. */
function firstTry(): boolean {
  try {
    const now = Date.now();
    if (now - Number(sessionStorage.getItem(LAST) ?? 0) < PAUSE_MS) return false;
    sessionStorage.setItem(LAST, String(now));
    return true;
  } catch {
    // With no storage, a second failure cannot be seen, so the page stays.
    return false;
  }
}

/**
 * A new version removes the files of the old one. A page that was open before cannot load its
 * next part, so it opens again with the new version. A navigation also stops the parts that still
 * load. That page is not old, and a reload would cancel the navigation.
 */
export function watchStaleBuilds(page: Window, outdated = () => isOutdated(page)) {
  let left = Number.NEGATIVE_INFINITY;
  page.addEventListener("beforeunload", () => {
    left = Date.now();
  });
  page.addEventListener("vite:preloadError", async () => {
    if (!navigator.onLine || !(await outdated().catch(() => false))) return;
    if (Date.now() - left < LEAVE_MS) return;
    // The sign-in dialog has its own retry that preserves the pending verification.
    if (page.document.querySelector("dialog.auth-sheet:modal")) return;
    if (firstTry()) page.location.reload();
  });
}

if (typeof window !== "undefined") watchStaleBuilds(window);
