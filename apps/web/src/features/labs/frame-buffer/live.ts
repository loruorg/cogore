import { screen } from "../decode-balance/screen";
import { between, bind, challenge, fields } from "../kit/state";
import type { LabMount } from "../lab";
import { duration } from "./model";
import { panel, picture } from "./still";
export const settings = challenge(
  fields(between(30, 120, 10), between(1, 4), between(0, 2), between(0, duration, 40)),
  ([ms, , , time], met) => met && time === duration && ms === 80,
);

export const mount: LabMount = (stage, env) => {
  let ms = 80,
    capacity = 3,
    policy = 0,
    time = duration;
  const ui = screen(
    stage,
    env,
    panel,
    () => picture(ms, capacity, policy, time, true),
    (i, v) => {
      time = duration;
      if (i === 0) ms = v;
      else policy = v;
    },
    (i) => {
      if (i === 0) {
        time = 0;
        ui.run(duration / 40, 0.14, () => {
          time += 40;
        });
      } else {
        ms = 80;
        capacity = 3;
        policy = 0;
        time = duration;
        ui.set(0, ms);
        ui.set(1, 0);
      }
    },
  );
  ui.scene.addEventListener(
    "click",
    (e) => {
      if (!(e.target instanceof HTMLElement) || !e.target.dataset.pick) return;
      ui.stop();
      time = duration;
      capacity = Number(e.target.dataset.pick);
      ui.paint();
    },
    { signal: ui.signal },
  );
  bind(
    stage,
    settings,
    () => [ms, capacity, policy, time],
    (v) => {
      [ms, capacity, policy, time] = v;
      ui.set(0, ms);
      ui.set(1, policy);
      ui.paint();
    },
  );
  return ui.close;
};
