import { screen } from "../decode-balance/screen";
import { clamp } from "../kit/motion";
import { drag } from "../kit/plot";
import { between, bind, challenge, fields, flag } from "../kit/state";
import type { LabMount } from "../lab";
import { panel, picture } from "./still";
export const settings = challenge(
  fields(between(18, 78), between(0.1, 0.95, 0.05), between(0.5, 0.95, 0.01), flag),
  ([gap, , , perClass], met) => met && !perClass && gap === 20,
);

export const mount: LabMount = (stage, env) => {
  let gap = 20,
    limit = 0.3,
    minScore = 0.7,
    perClass = true;
  const ui = screen(
    stage,
    env,
    panel,
    () => picture(gap, limit, perClass, minScore),
    (i, v) => {
      if (i === 0) gap = v;
      else if (i === 1) limit = v;
      else if (i === 2) minScore = v;
      else perClass = !v;
    },
    () => {
      gap = 20;
      limit = 0.3;
      minScore = 0.7;
      perClass = true;
      ui.set(0, gap);
      ui.set(1, limit);
      ui.set(2, minScore);
      ui.set(3, 0);
    },
  );
  drag(ui.scene, { ...env, signal: ui.signal }, (x, _, target) => {
    if (!target.closest("svg")) return;
    const move = (u: number) => {
      gap = clamp(Math.round(u * 360 - 120), 18, 78);
      ui.set(0, gap);
      ui.paint();
    };
    move(x);
    return move;
  });
  bind(
    stage,
    settings,
    () => [gap, limit, minScore, perClass],
    (v) => {
      [gap, limit, minScore, perClass] = v;
      ui.set(0, gap);
      ui.set(1, limit);
      ui.set(2, minScore);
      ui.set(3, Number(!perClass));
      ui.paint();
    },
  );
  return ui.close;
};
