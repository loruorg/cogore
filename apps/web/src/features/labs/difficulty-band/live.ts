import { actions, button, exhibit, parameter } from "../environment-loop/view";
import { between, bind, challenge, fields, list } from "../kit/state";
import type { LabMount } from "../lab";
import { batch, initial } from "./model";
import { picture } from "./still";
export const settings = challenge(
  fields(list(between(0, 2), 8), between(2, 8, 2), between(21, 1e8)),
  ([tasks, size, seed]) =>
    tasks.includes(0) && tasks.includes(2) && batch(tasks, size, seed).signal > 0.76,
);

export const mount: LabMount = (stage, env) => {
  let tasks = initial.slice(),
    size = 4,
    seed = 21;
  bind(
    stage,
    settings,
    () => [tasks, size, seed],
    (v) => {
      [tasks, size, seed] = v;
    },
  );
  const ui = exhibit(stage, env, () => picture(tasks, size, seed, true), {
    press: (key) => {
      const i = Number(key);
      tasks[i] = ((tasks[i] ?? 0) + 1) % 3;
      ui.paint();
    },
  });
  const count = parameter("Answers per task", 2, 8, 2, size, (v) => {
    size = v;
    ui.paint();
  });
  stage.append(
    actions(
      count.element,
      button(
        "Draw batch",
        () => {
          seed++;
          ui.paint();
        },
        true,
      ),
      button("Reset", () => {
        tasks = initial.slice();
        size = 4;
        seed = 21;
        count.set(size);
        ui.paint();
      }),
    ),
  );
  return ui.close;
};
