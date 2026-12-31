import { completeOpenPage, laterSteps } from "./keep";

/** What the browser says about the line. Most desktop browsers give no `type`. */
export interface Line {
  saveData?: boolean;
  type?: string;
  effectiveType?: string;
}
/**
 * Fetch pages ahead only on a line that is free to use. A phone that does not name its line
 * can be on mobile data, so it saves only what the visitor opens.
 */
export function mayFetchAhead(line: Line | undefined, handheld: boolean): boolean {
  if (line?.saveData) return false;
  if (line?.effectiveType && line.effectiveType !== "4g") return false;
  if (line?.type && line.type !== "unknown") return ["wifi", "ethernet"].includes(line.type);
  return !handheld;
}

const START_MS = 5000;
const PAUSE_MS = 1500;
/** The visitor is busy for this long after each act. */
const QUIET_MS = 3000;
const ACTS = ["pointerdown", "keydown", "input", "wheel", "touchmove", "scroll"] as const;
const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

function allowed() {
  const line = (navigator as Navigator & { connection?: Line }).connection;
  return navigator.onLine && mayFetchAhead(line, matchMedia("(pointer: coarse)").matches);
}

/** Save the main pages one at a time, while the visitor does nothing else. */
export async function fetchAhead(
  registration: Pick<ServiceWorkerRegistration, "waiting">,
): Promise<void> {
  const opened = location.pathname;
  let act = performance.now();
  const listening = new AbortController();
  for (const name of ACTS)
    addEventListener(
      name,
      () => {
        act = performance.now();
      },
      { capture: true, passive: true, signal: listening.signal },
    );
  const work = async () => {
    for (const step of await laterSteps()) {
      while (document.hidden || performance.now() - act < QUIET_MS) {
        if (registration.waiting) return;
        await wait(PAUSE_MS);
      }
      if (registration.waiting || !allowed()) return;
      await step();
      await wait(PAUSE_MS);
    }
  };
  try {
    // Give the navigation its first chance to save the open page. This page is
    // needed on every connection, even when the browser cannot fetch ahead.
    await wait(START_MS);
    if (registration.waiting || !navigator.onLine || location.pathname !== opened) return;
    await completeOpenPage(opened);
    if (!allowed()) return;
    // One tab does the work for all.
    if (navigator.locks)
      await navigator.locks.request("cogore-fetch-ahead", { ifAvailable: true }, (lock) =>
        lock ? work() : undefined,
      );
    else await work();
  } finally {
    listening.abort();
  }
}
