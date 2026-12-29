import { actions, button, exhibit, parameter } from "../environment-loop/view";
import { between, bind, challenge, fields } from "../kit/state";
import type { LabMount } from "../lab";
import { pass } from "./model";
import { picture } from "./still";
export const settings = challenge(
  fields(between(-2, 2, 0.5), between(-3, 3, 0.5), between(0, 3)),
  ([x, w], met) => met && x < 0 && pass(x, w).loss === 4.5,
);

export const mount: LabMount = (stage, env) => {
  let x = 1,
    w = -1,
    phase = 0;
  bind(
    stage,
    settings,
    () => [x, w, phase],
    (v) => {
      [x, w, phase] = v;
    },
  );
  const ui = exhibit(stage, env, () => picture(x, w, phase, true), {
    press(key) {
      ui.stop();
      if (key === "x") {
        x = x === 2 ? -2 : x + 0.5;
        input.set(x);
      } else {
        w = w === -3 ? 3 : w - 0.5;
        weight.set(w);
      }
      ui.paint();
    },
  });
  const input = parameter("Input x", -2, 2, 0.5, x, (v) => {
    ui.stop();
    x = v;
    ui.paint();
  });
  const weight = parameter("Weight w", -3, 3, 0.5, w, (v) => {
    ui.stop();
    w = v;
    ui.paint();
  });
  stage.append(
    actions(
      button(
        "Send gradients",
        () => {
          phase = 0;
          ui.play(3, 0.48, () => {
            phase++;
          });
        },
        true,
      ),
      button("One step", () => {
        ui.stop();
        phase = (phase + 1) % 4;
        ui.paint();
      }),
      button("Reset", () => {
        ui.stop();
        input.set(1);
        weight.set(-1);
        x = 1;
        w = -1;
        phase = 0;
        ui.paint();
      }),
    ),
    actions(input.element, weight.element),
  );
  return ui.close;
};
