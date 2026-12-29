import { segments } from "../kit/controls";
import { surface } from "../kit/diagram";
import { bind, challenge, fields, oneOf } from "../kit/state";
import type { LabMount } from "../lab";
import { layout } from "./model";
import { view } from "./still";
export const settings = challenge(fields(oneOf(2, 4, 8, 16), oneOf(1, 2, 4)), ([tp, pp]) => {
  const { gb, seconds } = layout(tp, pp);
  return gb < 50 && seconds < 3;
});

export const mount: LabMount = (stage, env) => {
  let tp = 16,
    pp = 1;
  bind(
    stage,
    settings,
    () => [tp, pp],
    (v) => {
      [tp, pp] = v;
    },
  );
  const { panel, dials, stop } = surface(stage, env, ({ x, y }, origin) => {
    const n = Math.abs(y - origin.y) > 20 ? 16 : x < 118 ? 2 : x < 182 ? 4 : 8;
    if (tp !== n) {
      tp = n;
      tensor.set(String(n));
      draw();
    }
  });
  const draw = () => {
    panel.innerHTML = view(tp, pp);
  };
  const tensor = segments({
    label: "GPUs per tensor group",
    value: String(tp),
    choices: ["2", "4", "8", "16"].map((value) => ({ label: value, value })),
    onInput: (v) => {
      tp = Number(v);
      draw();
    },
  });
  const stages = segments({
    label: "Pipeline stages",
    value: String(pp),
    choices: ["1", "2", "4"].map((value) => ({ label: value, value })),
    onInput: (v) => {
      pp = Number(v);
      draw();
    },
  });
  dials.append(tensor.element, stages.element);
  draw();
  return stop;
};
