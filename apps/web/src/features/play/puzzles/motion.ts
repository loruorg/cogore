/** Motion helpers for answer puzzles. Reduced motion: the OS setting or the in-app setting. */
export function reducedMotion(): boolean {
  if (typeof document === "undefined") return true;
  if (document.documentElement.dataset.reducedMotion === "true") return true;
  return typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
}

/** The spring of tokens.css (`--ease-spring`) for WAAPI, which cannot read CSS variables. */
export const SPRING =
  "linear(0, 0.06, 0.24 9%, 0.69 19%, 0.95 28%, 1.03 35%, 1.04 41%, 1.01 55%, 1)";
export const EASE_OUT = "cubic-bezier(0.16, 1, 0.3, 1)";

/** The vertical offset that a transform (inline, transition or animation) gives an element now. */
export function offsetY(element: Element): number {
  const transform = getComputedStyle(element).transform;
  if (!transform || transform === "none") return 0;
  try {
    return new DOMMatrixReadOnly(transform).m42;
  } catch {
    return 0;
  }
}

/** The nearest ancestor that scrolls vertically, else the page. */
export function scrollParent(element: Element): HTMLElement {
  for (let node = element.parentElement; node; node = node.parentElement) {
    const { overflowY } = getComputedStyle(node);
    if ((overflowY === "auto" || overflowY === "scroll") && node.scrollHeight > node.clientHeight)
      return node;
  }
  return (document.scrollingElement as HTMLElement | null) ?? document.documentElement;
}

/**
 * The part of the scroll area that the player can see: below the floating top bar and above
 * the dock of the play screen, when they exist.
 */
export function visibleBand(scroller: HTMLElement, from: Element): { top: number; bottom: number } {
  const page = scroller === document.scrollingElement || scroller === document.documentElement;
  const box = page ? { top: 0, bottom: innerHeight } : scroller.getBoundingClientRect();
  let { top, bottom } = box;
  const game = from.closest(".game");
  const bar = game?.querySelector(".game-top")?.getBoundingClientRect();
  const dock = game?.querySelector(".play-dock")?.getBoundingClientRect();
  if (bar && bar.height > 0) top = Math.max(top, bar.bottom);
  if (dock && dock.height > 0) bottom = Math.min(bottom, dock.top);
  return { top, bottom };
}
