import { screen } from "../decode-balance/screen";
import { drag } from "../kit/plot";
import { between, bind, challenge, fields, flag } from "../kit/state";
import type { LabMount } from "../lab";
import { last } from "./model";
import { panel, picture } from "./still";
export const settings = challenge(
  fields(between(0, last), flag, flag),
  ([frame, weak], met) => met && !weak && frame === last,
);

export const mount: LabMount = (stage, env) => {
  let frame = 18,
    weak = false,
    motion = false;
  const ui = screen(
    stage,
    env,
    panel,
    () => picture(frame, weak, motion),
    (i, v) => {
      if (i === 0) frame = v;
      else if (i === 1) weak = !!v;
      else motion = !!v;
    },
    (i) => {
      if (i === 0) {
        frame = 0;
        ui.set(0, frame);
        ui.run(last, 0.17, () => {
          ui.set(0, ++frame);
        });
      } else {
        frame = 18;
        weak = false;
        motion = false;
        ui.set(0, 18);
        ui.set(1, 0);
        ui.set(2, 0);
      }
    },
  );
  drag(ui.scene, { ...env, signal: ui.signal }, (x, _, target) => {
    if (!target.closest(".lab-track-gap-dock")) return;
    ui.stop();
    const move = (u: number) => {
      frame = Math.round(last * u);
      ui.set(0, frame);
      ui.paint();
    };
    move(x);
    return move;
  });
  bind(
    stage,
    settings,
    () => [frame, weak, motion],
    (v) => {
      [frame, weak, motion] = v;
      ui.set(0, frame);
      ui.set(1, Number(weak));
      ui.set(2, Number(motion));
      ui.paint();
    },
  );
  return ui.close;
};
