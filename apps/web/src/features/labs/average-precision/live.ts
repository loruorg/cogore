import { screen } from "../decode-balance/screen";
import { between, bind, challenge, fields, oneOf } from "../kit/state";
import type { LabMount } from "../lab";
import { evaluate, proposals } from "./model";
import { panel, picture } from "./still";
export const settings = challenge(
  fields(between(0.35, 0.96, 0.01), oneOf(0.5, 0.75)),
  ([score, limit]) => {
    const q = evaluate(score, limit);
    return limit === 0.75 && q.recall === 0.75 && q.precision >= 0.6;
  },
);

export const mount: LabMount = (stage, env) => {
  let score = 0.85,
    limit = 0.5;
  const ui = screen(
    stage,
    env,
    panel,
    () => picture(score, limit, true),
    (i, v) => {
      if (i === 0) score = v;
      else limit = v ? 0.75 : 0.5;
    },
    () => {
      score = 0.85;
      limit = 0.5;
      ui.set(0, score);
      ui.set(1, 0);
    },
  );
  ui.scene.addEventListener(
    "click",
    (e) => {
      if (!(e.target instanceof HTMLElement)) return;
      const box = proposals[Number(e.target.dataset.pick)];
      if (box) {
        score = box.score;
        ui.set(0, score);
        ui.paint();
      }
    },
    { signal: ui.signal },
  );
  bind(
    stage,
    settings,
    () => [score, limit],
    (v) => {
      [score, limit] = v;
      ui.set(0, score);
      ui.set(1, Number(limit === 0.75));
      ui.paint();
    },
  );
  return ui.close;
};
