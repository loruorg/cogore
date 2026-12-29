import type { Control } from "./controls";
import { h, s } from "./dom";
import "./curve.css";

/** Keep the native range under the pointer. Its thumb and the graph use the same x scale. */
export function curve(
  stage: HTMLElement,
  dial: Control<number>,
  sample: (x: number) => number,
  format: (y: number) => string,
) {
  const label = stage.closest(".lab")?.querySelector<HTMLElement>("[data-curve-label]")
    ?.dataset.curveLabel;
  const root = dial.element;
  const input = root.querySelector("input");
  if (!label || !input) {
    stage.append(root);
    return () => {};
  }
  const min = Number(input.min);
  const max = Number(input.max);
  const count = Math.round((max - min) / Number(input.step));
  const line = s("polyline", {
    fill: "none",
    stroke: "currentColor",
    "stroke-width": 3,
    "vector-effect": "non-scaling-stroke",
  });
  const marker = h("span", { "aria-hidden": true });
  const readout = h("b");
  const graph = h(
    "div",
    { class: "lab-curve" },
    s("svg", { viewBox: "0 0 100 100", preserveAspectRatio: "none", "aria-hidden": true }, line),
    marker,
    input,
  );
  root.append(h("span", { class: "lab-curve-measure" }, label, " ", readout), graph);
  stage.prepend(root);
  let low = 0;
  let high = 0;
  const y = (value: number) => (100 * (high - value)) / (high - low || 1);
  const paint = () => {
    const value = sample(dial.value());
    marker.style.left = `${(100 * (dial.value() - min)) / (max - min)}%`;
    marker.style.top = `${y(value)}%`;
    readout.textContent = format(value);
  };
  input.addEventListener("input", paint);
  const refresh = () => {
    const values = Array.from({ length: count + 1 }, (_, i) =>
      sample(min + i * Number(input.step)),
    );
    low = Math.min(...values, 0);
    high = Math.max(...values, 0);
    line.setAttribute("points", values.map((v, i) => `${(100 * i) / count},${y(v)}`).join(" "));
    paint();
  };
  refresh();
  return refresh;
}
