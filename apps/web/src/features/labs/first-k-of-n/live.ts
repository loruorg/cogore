import { screen } from "../decode-balance/screen";
import { loop } from "../kit/motion";
import { between, bind, challenge, checked, fields } from "../kit/state";
import type { LabMount } from "../lab";
import { race } from "./model";
import { panel, picture } from "./still";
export const settings = challenge(
  checked(fields(between(4, 6), between(0, 63)), ([n, m]) => m < 1 << n),
  ([n, mask]) => mask > 0 && (mask & (mask - 1)) === 0 && race(n, mask).p99 <= 9,
);

export const mount: LabMount = (stage, env) => {
  let n = 4,
    mask = 0;
  const ui = screen(
    stage,
    env,
    panel,
    () => picture(n, mask, true),
    (_, v) => {
      n = v + 4;
      mask &= (1 << n) - 1;
      queueMicrotask(race);
    },
    () => {
      n = 4;
      mask = 0;
      ui.set(0, 0);
      queueMicrotask(race);
    },
  );
  let elapsed = 0,
    width = 0;
  let pieces: HTMLElement[] = [];
  const frames = loop(
    ui.scene,
    {
      signal: ui.signal,
      get calm() {
        return env.calm;
      },
    },
    (dt) => {
      elapsed = env.calm ? Infinity : elapsed + dt * 28;
      let finished = true;
      for (const p of pieces) {
        const ms = Number(p.dataset.ms);
        if (ms > elapsed) finished = false;
        p.style.translate = `${(Math.min(0, elapsed - ms) * width) / 36}px`;
      }
      if (finished && !env.calm) queueMicrotask(() => frames.play(false));
    },
  );
  function race() {
    if (env.calm || ui.signal.aborted) return;
    pieces = Array.from(ui.scene.querySelectorAll<HTMLElement>("[data-ms]"));
    width = pieces[0]?.parentElement?.clientWidth ?? 0;
    elapsed = 0;
    frames.once();
    frames.play(true);
  }
  ui.scene.addEventListener(
    "click",
    (e) => {
      const key =
        e.target instanceof Element
          ? e.target.closest<HTMLElement>("[data-pick]")?.dataset.pick
          : undefined;
      if (key !== undefined) {
        mask ^= 1 << Number(key);
        ui.paint();
        race();
      }
    },
    { signal: ui.signal },
  );
  bind(
    stage,
    settings,
    () => [n, mask],
    (v) => {
      [n, mask] = v;
      ui.set(0, n - 4);
      ui.paint();
    },
  );
  race();
  return ui.close;
};
