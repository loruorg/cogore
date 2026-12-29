import { actions, button, exhibit } from "../environment-loop/view";
import { between, bind, challenge, checked, fields, list } from "../kit/state";
import type { LabMount } from "../lab";
import { walls } from "./model";
import { picture } from "./still";
export const settings = challenge(
  checked(
    fields(list(between(0, 19), 0, 18), between(0, 1000)),
    ([cells]) => new Set(cells).size === cells.length && !cells.includes(15) && !cells.includes(4),
  ),
  ([walls, sweeps], met) => met && walls.length >= 4 && sweeps === 7,
);

export const mount: LabMount = (stage, env) => {
  let blocked = [...walls],
    sweeps = 2;
  bind(
    stage,
    settings,
    () => [blocked, sweeps],
    (v) => {
      [blocked, sweeps] = v;
    },
  );
  const ui = exhibit(stage, env, () => picture(blocked, sweeps, true), {
    press: (key) => {
      ui.stop();
      const index = Number(key);
      blocked = blocked.includes(index) ? blocked.filter((i) => i !== index) : [...blocked, index];
      sweeps = 0;
      ui.paint();
    },
  });
  stage.append(
    actions(
      button(
        "Run sweeps",
        () =>
          ui.play(20, 0.105, () => {
            sweeps++;
          }),
        true,
      ),
      button("One sweep", () => {
        ui.stop();
        sweeps++;
        ui.paint();
      }),
      button("Reset", () => {
        ui.stop();
        sweeps = 2;
        blocked = [...walls];
        ui.paint();
      }),
    ),
  );
  return ui.close;
};
