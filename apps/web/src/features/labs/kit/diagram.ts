import type { LabEnv } from "../lab";
import { h } from "./dom";
import "./diagram.css";

/** The same picture and measurements in print and at the live controls.
 * Only use lab constants and computed numbers here. No user text. */
export function diagram(
  id: string,
  art: string,
  description: string,
  metrics: readonly [string, string][],
  note: string,
  pass: boolean,
  example = "",
) {
  const readings = metrics
    .map(([name, value]) => `<div><dt>${name}</dt><dd>${value}</dd></div>`)
    .join("");
  return `<figure class="lab-${id}-plot" data-diagram data-lab-solved="${pass}"><svg viewBox="0 0 320 220" role="img" aria-label="${description}" fill="var(--silk)">${art}</svg>
    <dl>${readings}</dl><figcaption><strong data-pass="${pass}">${pass ? "✓" : "!"}</strong> ${note}</figcaption></figure>${example ? `<p data-diagram-example>${example}</p>` : ""}`;
}

export const label = (
  x: number,
  y: number,
  text: string | number,
  anchor: "middle" | "start" | "end" = "middle",
  fill = "var(--silk)",
  size = 15,
) =>
  `<text x="${x}" y="${y}" text-anchor="${anchor}" font-size="${size}" fill="${fill}">${text}</text>`;

type Point = { x: number; y: number };
/** Keep pointer capture on the stable host when a step replaces the drawing.
 * The native controls below the drawing provide the same keyboard actions. */
export function surface(
  stage: HTMLElement,
  env: LabEnv,
  move: (point: Point, origin: Point, down: boolean) => void,
) {
  const panel = h("div", { role: "status", "aria-atomic": "true", "data-diagram-surface": "" });
  const dials = h("div", { "data-diagram-dials": "" });
  stage.append(panel, dials);
  let drag: { id: number; origin: Point; matrix: DOMMatrix } | undefined;
  const local = new AbortController();
  const options = { signal: local.signal };
  env.signal.addEventListener("abort", () => local.abort(), options);
  const point = (e: PointerEvent, matrix: DOMMatrix) =>
    new DOMPoint(e.clientX, e.clientY).matrixTransform(matrix);
  panel.addEventListener(
    "pointerdown",
    (e) => {
      if (e.button !== 0 || !e.isPrimary) return;
      const svg = panel.querySelector("svg");
      const matrix = svg?.getScreenCTM()?.inverse();
      if (!svg || !matrix || !(e.target instanceof Node && svg.contains(e.target))) return;
      const origin = point(e, matrix);
      drag = { id: e.pointerId, origin, matrix };
      stage.dataset.moved = "";
      panel.setPointerCapture(e.pointerId);
      move(origin, origin, true);
    },
    options,
  );
  panel.addEventListener(
    "pointermove",
    (e) => {
      if (drag?.id === e.pointerId) move(point(e, drag.matrix), drag.origin, false);
    },
    options,
  );
  panel.addEventListener(
    "lostpointercapture",
    () => {
      drag = undefined;
    },
    options,
  );
  return {
    panel,
    dials,
    motion: {
      get calm() {
        return env.calm;
      },
      signal: local.signal,
    },
    stop: () => {
      local.abort();
      stage.replaceChildren();
    },
  };
}
