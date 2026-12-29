import { actions, button, exhibit } from "../environment-loop/view";
import { bind, challenge, fields, flag, list } from "../kit/state";
import type { LabMount } from "../lab";
import { initial } from "./model";
import { picture } from "./still";
export const settings = challenge(
  fields(list(flag, 8)),
  ([rewards]) => rewards.filter(Boolean).length === 6,
);

export const mount: LabMount = (stage, env) => {
  let rewards = initial.slice();
  bind(
    stage,
    settings,
    () => [rewards],
    (v) => {
      [rewards] = v;
    },
  );
  const ui = exhibit(stage, env, () => picture(rewards, true), {
    press: (key) => {
      const i = Number(key);
      rewards[i] = !rewards[i];
      ui.paint();
    },
  });
  stage.append(
    actions(
      button(
        "All correct",
        () => {
          rewards.fill(true);
          ui.paint();
        },
        true,
      ),
      button("All wrong", () => {
        rewards.fill(false);
        ui.paint();
      }),
      button("Reset", () => {
        rewards = initial.slice();
        ui.paint();
      }),
    ),
  );
  return ui.close;
};
