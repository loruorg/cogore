import type { LabEnv } from "../lab";

/** Show which readings changed at the end of a drag, even if the labels stay the same. */
export function readings(stage: HTMLElement, env: LabEnv) {
  const cells = () => [...stage.querySelectorAll("dd")];
  let prior = cells().map((cell) => cell.textContent);
  return () => {
    prior = cells().map((cell, i) => {
      const next = cell.textContent;
      if (prior[i] !== next && !env.calm && !document.hidden) {
        const box = cell.getBoundingClientRect();
        if (box.bottom > 0 && box.top < innerHeight)
          cell.animate([{ translate: "0 5px" }, { translate: "0 0" }], {
            duration: 160,
            easing: "ease-out",
          });
      }
      return next;
    });
  };
}

/** Match moving marks by their model IDs. The final drawing is also the still. */
export function redraw(panel: HTMLElement, html: string, env: LabEnv) {
  if (env.calm || document.hidden || !panel.isConnected || !panel.querySelector("[data-travel]")) {
    panel.innerHTML = html;
    return;
  }
  const positions = new Map(
    [...panel.querySelectorAll<HTMLElement>("[data-travel]")].map((node) => [
      node.dataset.travel,
      node.getBoundingClientRect(),
    ]),
  );
  panel.innerHTML = html;
  // Read every box before starting animations. A style write can force layout on the next read.
  const moves: { node: Element; dx: number; dy: number }[] = [];
  for (const node of panel.querySelectorAll<HTMLElement>("[data-travel]")) {
    const old = positions.get(node.dataset.travel);
    if (!old) continue;
    const next = node.getBoundingClientRect();
    if (next.bottom < 0 || next.top > innerHeight) continue;
    const unit = node instanceof SVGGraphicsElement ? (node.getScreenCTM()?.a ?? 1) : 1;
    const dx = (old.x - next.x) / unit,
      dy = (old.y - next.y) / unit;
    if (Math.abs(dx) + Math.abs(dy) > 0.5) moves.push({ node, dx, dy });
  }
  for (const { node, dx, dy } of moves) {
    node.animate([{ translate: `${dx}px ${dy}px` }, { translate: "0 0" }], {
      duration: 220,
      easing: "ease-out",
    });
  }
}
