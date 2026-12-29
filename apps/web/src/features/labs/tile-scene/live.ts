import { screen } from "../decode-balance/screen";
import { clamp } from "../kit/motion";
import { drag } from "../kit/plot";
import { between, bind, challenge, fields, flag } from "../kit/state";
import type { LabMount } from "../lab";
import { layouts } from "./model";
import { panel, picture } from "./still";
export const settings = challenge(
  fields(between(0, 3), between(0, 216, 12), flag),
  ([grid, overlap, merge], met) => met && grid === 2 && overlap === 84 && merge,
);

export const mount: LabMount = (stage, env) => {
  let layout = 1,
    overlap = 0,
    merge = false;
  const ui = screen(
    stage,
    env,
    panel,
    () => picture(layout, overlap, merge),
    (i, v) => {
      if (i === 0) layout = v;
      else if (i === 1) overlap = v;
      else merge = !!v;
    },
    () => {
      layout = 1;
      overlap = 0;
      merge = false;
      ui.set(0, 1);
      ui.set(1, 0);
      ui.set(2, 0);
    },
  );
  drag(ui.scene, { ...env, signal: ui.signal }, (x, y, target) => {
    if (!target.closest("svg") || !layout) return;
    const [cols, rows] = layouts[layout] ?? layouts[1];
    const line = (clamp(Math.round(x * cols), 1, cols - 1) * 360) / cols;
    const vertical = rows === 1 || Math.abs(x * 360 - line) <= Math.abs(y * 180 - 90);
    const move = (u: number, v: number) => {
      const distance = vertical ? u * 360 - line : v * 180 - 90;
      overlap = 12 * clamp(Math.round(Math.abs(distance)), 0, 18);
      ui.set(1, overlap);
      ui.paint();
    };
    move(x, y);
    return move;
  });
  bind(
    stage,
    settings,
    () => [layout, overlap, merge],
    (v) => {
      [layout, overlap, merge] = v;
      ui.set(0, layout);
      ui.set(1, overlap);
      ui.set(2, Number(merge));
      ui.paint();
    },
  );
  return ui.close;
};
