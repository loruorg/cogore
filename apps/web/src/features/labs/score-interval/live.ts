import { actions, exhibit, parameter } from "../environment-loop/view";
import { curve } from "../kit/curve";
import { predict } from "../kit/predict";
import { between, bind, challenge, fields } from "../kit/state";
import type { LabMount } from "../lab";
import { paired } from "./model";
import { picture } from "./still";
export const settings = challenge(
  fields(between(200, 2000, 100), between(25, 60, 5)),
  ([n, both]) => n === 200 && paired(n, both).lo > 0.015,
);

export const mount: LabMount = (stage, env) => {
  let n = 400,
    both = 40;
  bind(
    stage,
    settings,
    () => [n, both],
    (v) => {
      [n, both] = v;
    },
  );
  const count = parameter("Task pairs", 200, 2000, 100, n, (v) => {
    n = v;
    ui.paint();
  });
  const overlap = parameter(
    "Both pass",
    25,
    60,
    5,
    both,
    (v) => {
      both = v;
      refresh();
      ui.paint();
    },
    (v) => `${v}%`,
  );
  const ui = exhibit(stage, env, () => picture(n, both, true), {
    press: () => {
      both = both === 60 ? 25 : both + 5;
      overlap.set(both);
      refresh();
      ui.paint();
    },
  });
  stage.append(actions(overlap.element));
  const refresh = curve(
    stage,
    count,
    (v) => 100 * paired(v, both).lo,
    (v) => v.toFixed(1),
  );
  predict(
    stage,
    count.element,
    2000,
    "At 2,000 pairs, where is the lower limit of the 95% interval?",
    ["Below 0", "At 0", "Above 0"],
    () => {
      const { lo } = paired(n, both);
      return lo > 0 ? "Above 0" : lo < 0 ? "Below 0" : "At 0";
    },
  );
  return ui.close;
};
