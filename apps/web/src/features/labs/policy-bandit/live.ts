import { actions, button, exhibit } from "../environment-loop/view";
import { between, bind, challenge, fields, flag } from "../kit/state";
import type { LabMount } from "../lab";
import { sample } from "./model";
import { picture } from "./still";
export const settings = challenge(
  fields(between(0, 5000), flag),
  ([n, bestB]) => !bestB && sample(n, true, bestB).p < 0.05 && sample(n, false, bestB).p < 0.05,
);

export const mount: LabMount = (stage, env) => {
  let n = 12,
    bestB = true;
  bind(
    stage,
    settings,
    () => [n, bestB],
    (v) => {
      [n, bestB] = v;
    },
  );
  const reset = () => {
    ui.stop();
    n = 0;
    ui.paint();
  };
  const ui = exhibit(stage, env, () => picture(n, bestB, true), {
    press: (key) => {
      bestB = key === "B";
      reset();
    },
  });
  stage.append(
    actions(
      button(
        "Draw 24",
        () =>
          ui.play(24, 0.09, () => {
            n++;
          }),
        true,
      ),
      button("Draw one", () => {
        ui.stop();
        n++;
        ui.paint();
      }),
      button("Reset", reset),
    ),
  );
  return ui.close;
};
