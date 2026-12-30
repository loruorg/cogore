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
if (typeof window !== "undefined")
  window.addEventListener("vite:preloadError", (e) => reopenStalePage(e));
