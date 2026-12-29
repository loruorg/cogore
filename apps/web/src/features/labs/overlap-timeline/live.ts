import { screen } from "../decode-balance/screen";
import { clamp } from "../kit/motion";
import { drag } from "../kit/plot";
import { between, bind, challenge, fields, flag } from "../kit/state";
import type { LabMount } from "../lab";
import { schedule } from "./model";
import { panel, picture } from "./still";
export const settings = challenge(fields(between(0, 4), flag), ([overlap, flush]) => {
  const q = schedule(overlap, flush);
  return q.stop === 30 && q.end <= 39 && !q.leak;
});

export const mount: LabMount = (stage, env) => {
  let overlap = 0,
    flush = false;
  const ui = screen(
    stage,
    env,
    panel,
    () => picture(overlap, flush),
    (i, v) => {
      if (i === 0) overlap = v;
      else flush = !!v;
    },
    () => {
      overlap = 0;
      flush = false;
      ui.set(0, 0);
      ui.set(1, 0);
    },
  );
  drag(ui.scene, { ...env, signal: ui.signal }, (x, _, target) => {
    const cpu = target.closest("[data-cpu]");
    if (!cpu) return;
    const step = Math.max(1, Number(target.closest<HTMLElement>("[data-step]")?.dataset.step ?? 1));
    const scale = (48 * ui.scene.clientWidth) / cpu.getBoundingClientRect().width / step;
    const initial = overlap;
    return (u) => {
      overlap = clamp(Math.round(initial + (x - u) * scale), 0, 4);
      ui.set(0, overlap);
      ui.paint();
    };
  });
  bind(
    stage,
    settings,
    () => [overlap, flush],
    (v) => {
      [overlap, flush] = v;
      ui.set(0, overlap);
      ui.set(1, Number(flush));
      ui.paint();
    },
  );
  return ui.close;
};
