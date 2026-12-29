/**
 * The one reduced-motion source inside the board package. The OS setting and the app setting
 * (`data-reduced-motion="true"` on the root element) both turn motion into end states.
 */
export function reducedMotion(): boolean {
  if (typeof document === "undefined") return false;
  if (document.documentElement.dataset.reducedMotion === "true") return true;
  return typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
}

/** Call `listener` when either source changes. Returns a function that stops listening. */
export function watchReducedMotion(listener: (reduced: boolean) => void): () => void {
  if (typeof document === "undefined") return () => {};
  let current = reducedMotion();
  const check = () => {
    const next = reducedMotion();
    if (next === current) return;
    current = next;
    listener(next);
  };
  const media =
    typeof matchMedia === "function" ? matchMedia("(prefers-reduced-motion: reduce)") : undefined;
  media?.addEventListener("change", check);
  const observer = typeof MutationObserver === "function" ? new MutationObserver(check) : undefined;
  observer?.observe(document.documentElement, {
    attributes: true,
    attributeFilter: ["data-reduced-motion"],
  });
  return () => {
    media?.removeEventListener("change", check);
    observer?.disconnect();
  };
}
