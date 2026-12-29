import { actions, button, exhibit, parameter } from "../environment-loop/view";
import { clamp } from "../kit/motion";
import { between, bind, challenge, fields } from "../kit/state";
import type { LabMount } from "../lab";
import { advance, close, sample, steps } from "./model";
import { picture } from "./still";
export const settings = challenge(
  fields(between(0, steps), between(0, 4, 0.25), between(42, 1e8)),
  ([n, guidance, seed]) =>
    seed > 42 &&
    n === steps &&
    guidance <= 1.5 &&
    sample(n, guidance, seed).filter(close).length >= 0.99 * 192,
);

export const mount: LabMount = (stage, env) => {
  let n = 0,
    guidance = 0,
    seed = 42,
    points = sample(n, guidance, seed);
  bind(
    stage,
    settings,
    () => [n, guidance, seed],
    (v) => {
      [n, guidance, seed] = v;
      points = sample(n, guidance, seed);
    },
  );
  // Backtracking through the same noise must retrace the same samples.
  const path = new Map<number, typeof points>();
  const ui = exhibit(stage, env, () => picture(n, guidance, seed, points), {
    drag(x) {
      ui.stop();
      const next = clamp(Math.round(((316 * x - 16) * steps) / 284), 0, steps);
      if (next === n) return;
      if (!path.size) path.set(0, sample(0, guidance, seed));
      for (let i = 0; i < next; i++) {
        const from = path.get(i);
        if (from && !path.has(i + 1)) path.set(i + 1, advance(from, i, guidance));
      }
      points = path.get(next) ?? points;
      n = next;
      ui.paint();
    },
  });
  const reset = () => {
    ui.stop();
    path.clear();
    n = 0;
    points = sample(n, guidance, seed);
    ui.paint();
  };
  const step = () => {
    points = advance(points, n, guidance);
    n++;
  };
  const weight = parameter(
    "Guidance",
    0,
    4,
    0.25,
    guidance,
    (v) => {
      ui.stop();
      guidance = v;
      path.clear();
      points = sample(n, v, seed);
      ui.paint();
    },
    (v) => v.toFixed(2),
  );
  stage.append(
    actions(
      button(
        "Denoise",
        () => {
          if (n === steps) reset();
          ui.play(steps - n, 0.075, step);
        },
        true,
      ),
      button("One step", () => {
        ui.stop();
        if (n === steps) reset();
        step();
        ui.paint();
      }),
      button("New noise", () => {
        seed++;
        reset();
      }),
    ),
    actions(weight.element),
  );
  return ui.close;
};
