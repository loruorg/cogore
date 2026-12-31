export function compactStars(count: number, language: string): string {
  const format = new Intl.NumberFormat(language, {
    notation: "compact",
    maximumFractionDigits: 1,
  });
  const parts = format.formatToParts(count);
  const whole = parts.find((part) => part.type === "integer");
  const number =
    whole?.value.length === 1
      ? format.format(count)
      : new Intl.NumberFormat(language, { notation: "compact", maximumFractionDigits: 0 }).format(
          count,
        );
  return /^en(-|$)/i.test(language) ? number.replace(/K$/, "k") : number;
}

export function starLabel(count: number, language: string, template: string): string {
  return template.replace("{count}", count.toLocaleString(language));
}

export async function readStars(endpoint: string): Promise<number | null> {
  try {
    const response = await fetch(endpoint, {
      credentials: "omit",
      referrerPolicy: "no-referrer",
      redirect: "error",
      signal: AbortSignal.timeout(3000),
    });
    if (!response.ok) return null;
    const data: unknown = await response.json();
    if (!data || typeof data !== "object" || !("stars" in data)) return null;
    const count = data.stars;
    return typeof count === "number" && Number.isSafeInteger(count) && count >= 0 ? count : null;
  } catch {
    // An offline page keeps the count in the HTML.
    return null;
  }
}

export function scheduleStarUpdate(update: () => void): void {
  // WebKit can run the callback after navigation starts but before the page is hidden.
  let leaving = false;
  const leave = () => {
    leaving = true;
  };
  window.addEventListener("beforeunload", leave);
  window.addEventListener("pagehide", leave);
  const run = () => {
    window.removeEventListener("beforeunload", leave);
    window.removeEventListener("pagehide", leave);
    if (!leaving) update();
  };
  if (typeof window.requestIdleCallback === "function")
    window.requestIdleCallback(run, { timeout: 4000 });
  else window.setTimeout(run, 1000);
}

// All pages and links in a static build share one snapshot, including a failed read.
let snapshot: Promise<number | null> | undefined;
export function buildStars(endpoint: string): Promise<number | null> {
  snapshot ??= readStars(endpoint);
  return snapshot;
}
