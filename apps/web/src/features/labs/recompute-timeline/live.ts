import { surface } from "../kit/diagram";
import { h } from "../kit/dom";
import { redraw } from "../kit/redraw";
import { between, bind, challenge, fields } from "../kit/state";
import type { LabMount } from "../lab";
import { blocks, trace } from "./model";
import { view, x } from "./still";
export const settings = challenge(fields(between(0, 63)), ([mask]) => {
  const q = trace(mask);
  return q.peak <= 12 && q.extra <= 11;
});

export const mount: LabMount = (stage, env) => {
  let mask = 0;
  bind(
    stage,
    settings,
    () => [mask],
    (v) => {
      [mask] = v;
    },
  );
  const { panel, dials, stop } = surface(stage, env, ({ x: px }, _, down) => {
    if (!down) return;
    const phase = trace(mask).phases.find((p) => x(p.start + p.duration) > px);
    if (phase) toggle(phase.index);
  });
  const toggle = (i: number) => {
    mask ^= 1 << i;
    draw();
  };
  const buttons = blocks.map(({ gb, ms }, i) =>
    h(
      "button",
      {
        type: "button",
        "aria-label": `Recompute layer ${i + 1}, ${gb} GB, ${ms} ms`,
        onclick: () => toggle(i),
      },
      String(i + 1),
      h("span", {}, `${ms} ms`),
    ),
  );
  const draw = () => {
    redraw(panel, view(mask), env);
    buttons.forEach((b, i) => {
      b.setAttribute("aria-pressed", String(Boolean(mask & (1 << i))));
    });
  };
  const all = (v: number) => {
    mask = v;
    draw();
  };
  dials.append(
    h(
      "fieldset",
      { class: "lab-recompute-timeline-layers" },
      h("legend", {}, "Layers and extra time"),
      h("div", {}, ...buttons),
    ),
    h(
      "div",
      { class: "lab-recompute-timeline-presets" },
      h("button", { type: "button", onclick: () => all(0) }, "Store all"),
      h("button", { type: "button", onclick: () => all(63) }, "Recompute all"),
    ),
  );
  draw();
  return stop;
};
