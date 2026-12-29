import { segments, slider } from "../kit/controls";
import { surface } from "../kit/diagram";
import { clamp } from "../kit/motion";
import { redraw } from "../kit/redraw";
import { between, bind, challenge, fields, oneOf } from "../kit/state";
import type { LabMount } from "../lab";
import { access } from "./model";
import { view } from "./still";
export const settings = challenge(
  fields(oneOf(1, 2, 4, 8), between(0, 7)),
  ([stride, offset]) =>
    stride === 2 &&
    offset > 0 &&
    access(stride, offset).sectors.size === 9 &&
    access(stride, offset - 1).sectors.size < 9,
);

export const mount: LabMount = (stage, env) => {
  let stride = 2,
    offset = 1;
  bind(
    stage,
    settings,
    () => [stride, offset],
    (v) => {
      [stride, offset] = v;
    },
  );
  const { panel, dials, stop } = surface(stage, env, ({ x, y }) => {
    const i = clamp(y < 62 ? Math.floor(x / 40) : Math.floor(((x - 5) % 79) / 9), 0, 7);
    if (i !== offset) {
      offset = i;
      start.set(i);
      draw();
    }
  });
  const draw = () => {
    redraw(panel, view(stride, offset), env);
  };
  const start = slider({
    label: "Byte offset",
    min: 0,
    max: 7,
    step: 1,
    value: offset,
    text: (v) => `${v * 4} B`,
    onInput: (v) => {
      offset = v;
      draw();
    },
  });
  const spacing = segments({
    label: "Stride in words",
    value: String(stride),
    choices: ["1", "2", "4", "8"].map((value) => ({ label: value, value })),
    onInput: (v) => {
      stride = Number(v);
      draw();
    },
  });
  dials.append(start.element, spacing.element);
  draw();
  return stop;
};
