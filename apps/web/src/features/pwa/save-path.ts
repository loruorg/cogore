import { registerOffline } from "../../lib/register-pwa";
import { type PathProgress, pathSaved, savePath } from "./keep";

/** Pages open offline only through the service worker. */
export const canSaveOffline = (): boolean =>
  import.meta.env.PROD && "serviceWorker" in navigator && "caches" in window;

/**
 * Save a path for offline use: its page, its lessons, labs, cases, workshops and levels, and
 * the questions and cards of its tracks. Call it from an act of the visitor.
 */
export async function savePathOffline(
  id: string,
  options: {
    course?: boolean;
    signal?: AbortSignal;
    progress?: (state: PathProgress) => void;
  } = {},
): Promise<PathProgress> {
  if (!canSaveOffline()) throw new Error("This browser cannot save pages for offline use.");
  await registerOffline();
  await navigator.serviceWorker.ready;
  // Ask the browser to keep the files when the device is short of space. It may refuse.
  await navigator.storage?.persist?.().catch(() => false);
  return savePath(
    id,
    options.signal ?? new AbortController().signal,
    options.progress ?? (() => {}),
    options.course,
  );
}
export { type PathProgress, pathSaved };
