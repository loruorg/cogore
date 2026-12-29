import { actions, button, exhibit, parameter } from "../environment-loop/view";
import { between, bind, challenge, fields } from "../kit/state";
import type { LabMount } from "../lab";
import { picture } from "./still";
export const settings = challenge(
  fields(between(1, 12), between(100, 1500, 50)),
  ([, ms], met) => met && ms === 950,
);

export const mount: LabMount = (stage, env) => {
  let racks = 3,
    ms = 600;
  bind(
    stage,
    settings,
    () => [racks, ms],
    (v) => {
      [racks, ms] = v;
    },
  );
  const ui = exhibit(stage, env, () => picture(racks, ms, true), {
    press: (key) => {
      racks = Number(key);
      ui.paint();
    },
  });
  const time = parameter(
    "Rollout time",
    100,
    1500,
    50,
    ms,
    (v) => {
      ms = v;
      ui.paint();
    },
    (v) => `${v} ms`,
  );
  stage.append(
    actions(
      time.element,
      button("Slow service", () => {
        ms = 1500;
        time.set(ms);
        ui.paint();
      }),
      button("Reset", () => {
        ms = 600;
        racks = 3;
        time.set(ms);
        ui.paint();
      }),
    ),
  );
  return ui.close;
};
