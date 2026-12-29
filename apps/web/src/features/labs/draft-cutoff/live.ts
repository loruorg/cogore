import { screen } from "../decode-balance/screen";
import { drag } from "../kit/plot";
import { between, bind, challenge, fields, flag } from "../kit/state";
import type { LabMount } from "../lab";
import { curve } from "./model";
import { panel, picture } from "./still";
export const settings = challenge(
  fields(between(0, 6), flag),
  ([cut, busy]) => !busy && (curve(busy)[cut]?.rate ?? 0) >= 500,
);

export const mount: LabMount = (stage, env) => {
  let cut = 6,
    busy = true;
  const ui = screen(
    stage,
    env,
    panel,
    () => picture(cut, busy, true),
    (_, v) => {
      busy = !!v;
    },
    () => {
      cut = 6;
      busy = true;
      ui.set(0, 1);
    },
  );
  function select(n: number) {
    if (n !== cut) {
      cut = n;
      ui.paint();
    }
  }
  ui.scene.addEventListener(
    "click",
    (e) => {
      if (e.target instanceof Element) {
        const key = e.target.closest<HTMLElement>("[data-pick]")?.dataset.pick;
        if (key !== undefined) select(Number(key));
      }
    },
    { signal: ui.signal },
  );
  drag(ui.scene, { ...env, signal: ui.signal }, (x, _, t) => {
    if (!t.closest(".lab-draft-cutoff-draft")) return;
    const move = (u: number) => select(Math.min(6, Math.floor(u * 7)));
    move(x);
    return move;
  });
  bind(
    stage,
    settings,
    () => [cut, busy],
    (v) => {
      [cut, busy] = v;
      ui.set(0, Number(busy));
      ui.paint();
    },
  );
  return ui.close;
};
