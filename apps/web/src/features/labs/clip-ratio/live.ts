import { actions, exhibit, parameter } from "../environment-loop/view";
import { clamp } from "../kit/motion";
import { predict } from "../kit/predict";
import { between, bind, challenge, fields } from "../kit/state";
import type { LabMount } from "../lab";
import { objective } from "./model";
import { picture } from "./still";
export const settings = challenge(
  fields(between(0, 2, 0.01), between(0.05, 0.4, 0.05)),
  ([r, e], met) => met && Math.abs(objective(r, e).mean - 0.65) < 1e-6,
);

export const mount: LabMount = (stage, env) => {
  let r = 1.6,
    e = 0.2;
  bind(
    stage,
    settings,
    () => [r, e],
    (v) => {
      [r, e] = v;
    },
  );
  const ratio = parameter(
    "Probability ratio",
    0,
    2,
    0.01,
    r,
    (v) => {
      r = v;
      ui.paint();
    },
    (v) => v.toFixed(2),
  );
  const clip = parameter(
    "Clip width",
    0.05,
    0.4,
    0.05,
    e,
    (v) => {
      e = v;
      ui.paint();
    },
    (v) => v.toFixed(2),
  );
  const ui = exhibit(stage, env, () => picture(r, e), {
    drag: (x) => {
      const old = r;
      r = clamp(Math.round((304 * x - 20) / 1.32) / 100, 0, 2);
      if (Math.abs(r - 1 - e) < 0.035) r = 1 + e;
      if (r === old) return;
      ratio.set(r);
      ui.paint();
    },
  });
  stage.append(actions(ratio.element, clip.element));
  predict(
    stage,
    ratio.element,
    2,
    "When the ratio reaches 2, what is the mean score?",
    ["0.20", "0.40", "1.00"],
    () => objective(r, e).mean.toFixed(2),
  );
  return ui.close;
};
