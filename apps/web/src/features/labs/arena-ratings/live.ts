import { actions, button, exhibit } from "../environment-loop/view";
import { between, bind, challenge, fields } from "../kit/state";
import type { LabMount } from "../lab";
import { picture } from "./still";
export const settings = challenge(
  fields(between(6, 1e6), between(4, 1e6)),
  ([, b], met) => met && b >= 20,
);

export const mount: LabMount = (stage, env) => {
  let a = 6,
    b = 4;
  bind(
    stage,
    settings,
    () => [a, b],
    (v) => {
      [a, b] = v;
    },
  );
  const ui = exhibit(stage, env, () => picture(a, b, true), {
    press: (key) => {
      ui.stop();
      if (key === "a") a++;
      else b++;
      ui.paint();
    },
  });
  stage.append(
    actions(
      button(
        "Add balanced panel",
        () =>
          ui.play(10, 0.095, () => {
            a++;
            b++;
          }),
        false,
      ),
      button("Reset", () => {
        ui.stop();
        a = 6;
        b = 4;
        ui.paint();
      }),
    ),
  );
  return ui.close;
};
