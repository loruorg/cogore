import type { LabEnv } from "../lab";
import { clamp } from "./motion";

/** Coordinates in a stretched plot. Keep text and controls in HTML at their native size. */
export function plot(label: string, contents: string, height = 180) {
  return `<svg role="img" aria-label="${label}" viewBox="0 0 320 ${height}" width="100%" height="${height}" preserveAspectRatio="none" fill="none">${contents}</svg>`;
}

export function trace(count: number, point: (index: number) => readonly [number, number]) {
  return Array.from({ length: count }, (_, i) => {
    const [x, y] = point(i);
    return `${i ? "L" : "M"}${+x.toFixed(2)} ${+y.toFixed(2)}`;
  }).join("");
}

/** A missing part is a mount error. The host restores the static picture. */
export function part<T extends HTMLElement = HTMLElement>(stage: HTMLElement, selector: string) {
  const node = stage.querySelector<T>(selector);
  if (!node) throw new Error(`Missing lab element ${selector}`);
  return node;
}

/** The callback selects a handle on press. Capture on the stable plot as the picture changes. */
export function drag(
  plot: HTMLElement,
  env: LabEnv,
  start: (x: number, y: number, target: Element) => ((x: number, y: number) => void) | undefined,
) {
  const options = { signal: env.signal };
  let move: ReturnType<typeof start>;
  function position(event: PointerEvent) {
    const box = plot.getBoundingClientRect();
    return [
      clamp((event.clientX - box.left) / box.width, 0, 1),
      clamp((event.clientY - box.top) / box.height, 0, 1),
    ] as const;
  }
  plot.addEventListener(
    "pointerdown",
    (event) => {
      if (!event.isPrimary || event.button !== 0 || !(event.target instanceof Element)) return;
      const [x, y] = position(event);
      move = start(x, y, event.target);
      if (move) {
        plot.closest<HTMLElement>("[data-lab]")?.setAttribute("data-moved", "");
        plot.setPointerCapture(event.pointerId);
      }
    },
    options,
  );
  plot.addEventListener(
    "pointermove",
    (event) => {
      if (plot.hasPointerCapture(event.pointerId)) move?.(...position(event));
    },
    options,
  );
  plot.addEventListener(
    "lostpointercapture",
    () => {
      move = undefined;
    },
    options,
  );
}

/** A plot has one status sentence. Text comes from the lab, never from input. */
export function outcome(pass: boolean, note: string) {
  return `<p data-note data-lab-solved="${pass}" data-plot-result="${pass}"><strong aria-hidden="true">${pass ? "✓" : "!"}</strong>${note}</p>`;
}

/** Disabled copy of the kit choices for print and pages without JavaScript. */
export function stillSegments(label: string, choices: readonly string[], selected: string) {
  return `<fieldset class="lab-segments" disabled><legend>${label}</legend><div>${choices.map((text) => `<label><input type="radio" ${text === selected ? "checked" : ""}><span>${text}</span></label>`).join("")}</div></fieldset>`;
}
