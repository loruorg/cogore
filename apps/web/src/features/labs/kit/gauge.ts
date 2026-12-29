import type { LabEnv } from "../lab";
import { h } from "./dom";
import { redraw } from "./redraw";
import "./gauge.css";

/** For fixed labels and computed values only. The same readout appears in print and live. */
export function gauge(metrics: readonly [string, string][], note: string, pass: boolean) {
  return `<div data-gauge data-lab-solved="${pass}"><dl>${metrics.map(([key, value]) => `<div><dt>${key}</dt><dd>${value}</dd></div>`).join("")}</dl><p><strong style="color:var(--${pass ? "ok" : "hot"})">${pass ? "✓" : "!"}</strong>${note}</p></div>`;
}

/** A native range over a drawn object. The lab sets its position, width and height. */
export function grip(
  label: string,
  min: number,
  max: number,
  step: number,
  value: number,
  change: (next: number) => void,
) {
  const input = h("input", {
    type: "range",
    "aria-label": label,
    "data-grip": "",
    min,
    max,
    step,
    value,
    dir: "ltr",
  });
  input.addEventListener("input", () => change(input.valueAsNumber));
  return input;
}

/** Keep the controls and focus in place when the picture changes. */
export function instrument(stage: HTMLElement, env: LabEnv, draw: () => string) {
  const picture = h("div", { "data-picture": "" });
  const panel = h("div", { "data-instrument": "" }, picture);
  const status = h("span", { role: "status", class: "sr-only" });
  stage.append(panel, status);
  let timer: ReturnType<typeof setTimeout> | undefined;
  function update() {
    redraw(picture, draw(), env);
    clearTimeout(timer);
    timer = setTimeout(() => {
      status.textContent = Array.from(
        picture.querySelectorAll("dt,dd,[data-gauge] p"),
        (item) => item.textContent,
      ).join(" ");
    }, 300);
  }
  const stop = () => {
    clearTimeout(timer);
    stage.replaceChildren();
  };
  env.signal.addEventListener("abort", () => clearTimeout(timer), { once: true });
  picture.innerHTML = draw();
  return { picture, panel, update, stop };
}
