import { button, slider, toggle } from "../kit/controls";
import { h } from "../kit/dom";
import { loop } from "../kit/motion";
import { redraw } from "../kit/redraw";
import type { LabEnv } from "../lab";

// Shared presentation for the small study simulations. Only local model values
// and fixed labels go into the build-time markup.
export const pct = (x: number, places = 0) => `${(100 * x).toFixed(places)}%`;
export const sign = (x: number, digits = 2) => `${x > 0 ? "+" : ""}${x.toFixed(digits)}`;
export const rows = (count: number, item: (i: number) => string) =>
  Array.from({ length: count }, (_, i) => item(i)).join("");
export const ink = "var(--silk)",
  faint = "var(--silk-muted)",
  base = "var(--mask-raised)",
  dim = "var(--border-strong)",
  good = "var(--ok)",
  bad = "var(--hot)";
export function svg(width: number, height: number, label: string, content: string) {
  return `<svg viewBox="0 0 ${width} ${height}" role="img" aria-label="${label}" fill="currentColor">${content}</svg>`;
}
export function line(x: number, y: number, a: number, b: number, color = ink, w = 2) {
  return `<path d="M${x} ${y}L${a} ${b}" fill="none" stroke="${color}" stroke-linecap="round" stroke-width="${w}"/>`;
}
export function dot(x: number, y: number, r: number, color = ink) {
  return `<circle cx="${x}" cy="${y}" r="${r}" fill="${color}"/>`;
}
export function label(x: number, y: number, words: string, size = 16, color = ink) {
  return `<text x="${x}" y="${y}" font-size="${size}" text-anchor="middle" fill="${color}">${words}</text>`;
}
export function metrics(...fields: [string, number | string][]) {
  return `<dl>${fields.map(([name, n]) => `<div><dt>${name}</dt><dd>${n}</dd></div>`).join("")}</dl>`;
}
export function target(live: boolean, key: string, name: string, content: string, attrs = "") {
  const tag = live ? "button" : "span";
  if (!live) attrs = attrs.replace("aria-pressed", "data-active");
  return `<${tag} ${live ? `type="button" data-key="${key}" aria-label="${name}"` : ""} ${attrs}>${content}</${tag}>`;
}
export function frame(name: string, art: string, numbers: string, text: string, solved: boolean) {
  return `<div class="${name}" data-experiment data-lab-solved="${solved}"><div data-art>${art}</div>${numbers}<p>${text}</p></div>`;
}
export function snapshot(picture: string, lesson: string) {
  return `${picture}<p data-experiment-example>${lesson}</p>`;
}
export function parameter(
  name: string,
  min: number,
  max: number,
  step: number,
  value: number,
  onInput: (x: number) => void,
  text: (x: number) => string = String,
) {
  return slider({ label: name, min, max, step, value, onInput, text });
}
export function check(name: string, value: boolean, onInput: (x: boolean) => void) {
  return toggle({ label: name, value, onInput }).element;
}
export function actions(...items: HTMLElement[]) {
  return h("div", { "data-experiment-controls": true }, ...items);
}
export { button };

interface Interaction {
  press?: (key: string) => void;
  drag?: (x: number, y: number, key: string) => void;
}
// Keep native parameter inputs outside the changing drawing. Keep the same
// focus and pointer capture through changes to the objects in the drawing.
export function exhibit(
  stage: HTMLElement,
  env: LabEnv,
  render: () => string,
  events: Interaction = {},
) {
  const panel = h("div", { "data-drawing": true });
  const status = h("div", { class: "sr-only", role: "status" });
  stage.append(panel, status);
  const opts = { signal: env.signal };
  const paint = (announce = true) => {
    const focused = document.activeElement;
    const key =
      focused instanceof HTMLElement && panel.contains(focused) ? focused.dataset.key : undefined;
    redraw(panel, render(), env);
    if (key)
      panel.querySelector<HTMLElement>(`[data-key="${key}"]`)?.focus({ preventScroll: true });
    if (announce)
      status.textContent = [...panel.querySelectorAll("dt, dd, p, [data-audit]")]
        .map((n) => n.textContent)
        .join(" ");
  };
  paint(false);
  panel.addEventListener(
    "click",
    (event) => {
      const key = (event.target as Element).closest<HTMLElement>("[data-key]")?.dataset.key;
      if (key) events.press?.(key);
    },
    opts,
  );
  if (events.drag) {
    let drag: { box: DOMRect; key: string; id: number } | undefined;
    const move = (event: PointerEvent) => {
      if (!drag || event.pointerId !== drag.id) return;
      const { box, key } = drag;
      events.drag?.(
        (event.clientX - box.left) / box.width,
        (event.clientY - box.top) / box.height,
        key,
      );
    };
    panel.addEventListener(
      "pointerdown",
      (event) => {
        const area = (event.target as Element).closest<HTMLElement>("[data-drag]");
        if (!area || event.button !== 0 || !event.isPrimary) return;
        drag = {
          box: area.getBoundingClientRect(),
          key: area.dataset.drag ?? "",
          id: event.pointerId,
        };
        stage.dataset.moved = "";
        panel.setPointerCapture(event.pointerId);
        move(event);
      },
      opts,
    );
    panel.addEventListener("pointermove", move, opts);
    panel.addEventListener(
      "lostpointercapture",
      () => {
        drag = undefined;
      },
      opts,
    );
  }
  // Advance discrete simulation steps only while visible. A new command
  // cancels the previous run. The kit schedules its next frame after draw.
  let stop = () => {};
  function play(count: number, seconds: number, step: () => void) {
    stop();
    if (env.calm) {
      for (let i = 0; i < count; i++) step();
      paint();
      return;
    }
    let elapsed = seconds;
    const run = new AbortController();
    stop = () => run.abort();
    const frames = loop(
      stage,
      {
        get calm() {
          return env.calm;
        },
        signal: run.signal,
      },
      (dt) => {
        if (env.calm) {
          while (count > 0) {
            step();
            count--;
          }
          paint();
          run.abort();
          stage.dispatchEvent(new Event("lab:result"));
          return;
        }
        elapsed += dt;
        if (elapsed < seconds) return;
        elapsed -= seconds;
        step();
        count--;
        paint(!count);
        stage.dispatchEvent(new Event(count ? "lab:change" : "lab:result"));
        if (!count)
          queueMicrotask(() => {
            frames.play(false);
            run.abort();
          });
      },
    );
  }
  env.signal.addEventListener("abort", () => stop(), { once: true });
  return {
    paint,
    play,
    stop: () => stop(),
    close: () => {
      stop();
      stage.replaceChildren();
    },
  };
}
