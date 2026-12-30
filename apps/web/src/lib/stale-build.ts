const LAST = "cogore:reloaded";
const PAUSE_MS = 60_000;

/**
 * A new version removes the files of the old one. A page that was open before cannot load its
 * next part, so it opens again with the new version. One time only: a file can also fail for
 * another reason.
 */
export function reopenStalePage(event: Event, reload = () => location.reload()) {
  if (!navigator.onLine) return;
  try {
    const now = Date.now();
    if (now - Number(sessionStorage.getItem(LAST) ?? 0) < PAUSE_MS) return;
    sessionStorage.setItem(LAST, String(now));
  } catch {
    // With no storage, a second failure cannot be seen, so the page stays.
    return;
  }
  event.preventDefault();
  reload();
}
// WebKit can cancel a module request during navigation. A departing document must
// never reload over the destination. Only a page that still paints needs recovery.
export function watchStaleBuilds(page: Window) {
  let pending: number | undefined;
  page.addEventListener("vite:preloadError", (event) => {
    // The sign-in dialog has its own retry that preserves the pending verification.
    if (page.document.querySelector("dialog.auth-sheet:modal")) return;
    reopenStalePage(event, () => {
      pending = page.requestAnimationFrame(() => page.location.reload());
    });
  });
  page.addEventListener("pagehide", () => {
    if (pending !== undefined) page.cancelAnimationFrame(pending);
  });
}

if (typeof window !== "undefined") watchStaleBuilds(window);
