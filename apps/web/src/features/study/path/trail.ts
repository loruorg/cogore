import { reducedMotion } from "../../../state/motion";

/** The meter in the head and the blocks of the trail answer each other. Gives the bars. */
export function linkMeter(root: HTMLElement, blocks: readonly HTMLElement[]) {
  const bars = [...root.querySelectorAll<HTMLElement>(".path-meter > span")];
  const place = (target: EventTarget | null) => {
    const bar = bars.findIndex((item) => item.contains(target as Node));
    if (bar >= 0) return { index: bar, fromBar: true };
    return { index: blocks.findIndex((item) => item.contains(target as Node)), fromBar: false };
  };
  const point = (index: number, fromBar = false) => {
    for (const [at, bar] of bars.entries()) bar.toggleAttribute("data-point", at === index);
    for (const [at, block] of blocks.entries())
      block.toggleAttribute("data-point", fromBar && at === index);
  };
  const follow = (event: Event) => {
    const { index, fromBar } = place(event.target);
    point(index, fromBar);
  };
  root.addEventListener("pointerover", (event) => {
    if (event.pointerType === "mouse") follow(event);
  });
  root.addEventListener("pointerleave", () => point(-1));
  root.addEventListener("focusin", follow);
  root.addEventListener("focusout", () => point(-1));
  for (const [index, bar] of bars.entries())
    bar.addEventListener("click", () => {
      const block = blocks[index];
      block?.scrollIntoView({
        block: block.offsetHeight > innerHeight / 2 ? "start" : "center",
        behavior: reducedMotion.value ? "auto" : "smooth",
      });
    });
  return bars;
}

/** Lights the line up to the present step. */
export function lightTrail(rows: readonly HTMLElement[], next: HTMLElement | undefined) {
  const end = next ? rows.indexOf(next) : rows.length;
  for (const [index, row] of rows.entries()) row.toggleAttribute("data-lit", index < end);
}

/**
 * Runs the light once from the step before the present one, and lands its stone. A step that
 * is off the screen keeps its end state. The marks stay, so that a later draw does not cut the
 * motion short.
 */
export function arrive(rows: readonly HTMLElement[], next: HTMLElement | undefined) {
  const box = next?.getBoundingClientRect();
  const seen = !!box && box.top < innerHeight && box.bottom > 0;
  for (const row of rows) {
    row.toggleAttribute("data-run", seen && row.nextElementSibling === next);
    row.toggleAttribute("data-land", seen && row === next);
  }
}

/** Escape closes a step or a panel, and a click outside closes the panel of the head. */
export function closeDetails(root: HTMLElement) {
  const panel = root.querySelector<HTMLDetailsElement>(".path-panel");
  document.addEventListener("click", (event) => {
    if (panel && !panel.contains(event.target as Node)) panel.open = false;
  });
  root.addEventListener("keydown", (event) => {
    if (event.key !== "Escape") return;
    const details = (event.target as Element).closest("details");
    if (!details) return;
    details.open = false;
    details.querySelector("summary")?.focus();
  });
}
