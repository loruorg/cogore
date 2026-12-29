import { segments, slider } from "../kit/controls";
import { surface } from "../kit/diagram";
import { clamp } from "../kit/motion";
import { redraw } from "../kit/redraw";
import { between, bind, challenge, fields, oneOf } from "../kit/state";
import type { LabMount } from "../lab";
import { view } from "./still";
export const settings = challenge(
  fields(between(1, 120), oneOf(1024, 4096, 16384)),
  ([, nodes], met) => met && nodes === 16384,
);

export const mount: LabMount = (stage, env) => {
  let work = 60,
    nodes = 4096;
  bind(
    stage,
    settings,
    () => [work, nodes],
    (v) => {
      [work, nodes] = v;
    },
  );
  const { panel, dials, stop } = surface(stage, env, ({ x }) => {
    const v = clamp(Math.round(((x - 8) * 240) / 304), 1, 120);
    if (work !== v) {
      work = v;
      interval.set(v);
      draw();
    }
  });
  const draw = () => {
    redraw(panel, view(work, nodes), env);
  };
  const interval = slider({
    label: "Work between saves",
    fine: true,
    min: 1,
    max: 120,
    step: 1,
    value: work,
    text: (v) => `${v} min`,
    onInput: (v) => {
      work = v;
      draw();
    },
  });
  const size = segments({
    label: "Nodes",
    value: String(nodes),
    choices: ["1024", "4096", "16384"].map((value) => ({ label: value, value })),
    onInput: (v) => {
      nodes = Number(v);
      draw();
    },
  });
  dials.append(interval.element, size.element);
  draw();
  return stop;
};
