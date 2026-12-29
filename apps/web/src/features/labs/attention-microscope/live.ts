import { between, bind, challenge, fields, oneOf } from "../kit/state";
import "../kit/diagram.css";
import { segments } from "../kit/controls";
import { h } from "../kit/dom";
import { clamp } from "../kit/motion";
import type { LabMount } from "../lab";
import { attend, start } from "./model";
import { caption, plane, table } from "./still";
export const settings = challenge(
  fields(between(-2, 2, 0.1), between(-2, 2, 0.1), oneOf(1, Math.SQRT2, 2, 4)),
  ([x, y, divisor]) => divisor === 2 && (attend({ x, y, divisor }).rows[1]?.weight ?? 0) > 0.85,
);

export const mount: LabMount = (stage, env) => {
  const q = { ...start };
  bind(
    stage,
    settings,
    () => [q.x, q.y, q.divisor],
    (v) => {
      [q.x, q.y, q.divisor] = v;
    },
  );
  const plot = h("button", {
    type: "button",
    class: "lab-attention-microscope-plane",
    "aria-label": "Move query with arrow keys",
  });
  const values = h("div", { class: "lab-attention-microscope-output", role: "status" });
  const show = (x = q.x, y = q.y) => {
    q.x = clamp(Math.round(x * 10), -20, 20) / 10;
    q.y = clamp(Math.round(y * 10), -20, 20) / 10;
    plot.innerHTML = plane(q);
    values.innerHTML = table(q);
  };
  const move = (event: PointerEvent) => {
    const r = plot.getBoundingClientRect();
    show(
      (((event.clientX - r.left) / r.width - 0.5) * 250) / 42,
      ((0.5 - (event.clientY - r.top) / r.height) * 250) / 42,
    );
  };
  plot.onpointerdown = (e) => {
    plot.setPointerCapture(e.pointerId);
    move(e);
  };
  plot.onpointermove = (e) => {
    if (plot.hasPointerCapture(e.pointerId)) move(e);
  };
  plot.onkeydown = (e) => {
    const step = e.shiftKey ? 0.5 : 0.1;
    if (!["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"].includes(e.key)) return;
    e.preventDefault();
    show(
      q.x + step * (Number(e.key === "ArrowRight") - Number(e.key === "ArrowLeft")),
      q.y + step * (Number(e.key === "ArrowUp") - Number(e.key === "ArrowDown")),
    );
  };
  plot.onclick = (e) => {
    if (!e.detail) show(0, 0);
  };
  const scale = segments({
    label: "Scale",
    value: String(q.divisor),
    choices: [1, Math.SQRT2, 2, 4].map((v) => ({
      label: v === Math.SQRT2 ? "√2" : String(v),
      value: String(v),
    })),
    onInput(v) {
      q.divisor = Number(v);
      show();
      if (!env.calm)
        for (const bar of values.querySelectorAll("i"))
          bar.animate([{ opacity: 0.3 }, { opacity: 1 }], { duration: 180 });
    },
  });
  stage.append(
    h(
      "div",
      { class: "lab-attention-microscope-scene" },
      h("div", { class: "lab-attention-microscope-pair" }, plot, values),
      h(
        "div",
        { "data-diagram-dials": "", class: "lab-attention-microscope-tools" },
        scale.element,
        h("button", { type: "button", onclick: () => show(0, 0) }, "Center query"),
      ),
      h("small", {}, caption),
    ),
  );
  show();
  return () => stage.replaceChildren();
};
