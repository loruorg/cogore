import { actions, button, exhibit, parameter, pct } from "../environment-loop/view";
import { between, bind, challenge, fields, flag, list } from "../kit/state";
import type { LabMount } from "../lab";
import { initial } from "./model";
import { picture } from "./still";
export const settings = challenge(
  fields(list(flag, 5), between(0, 359), between(0.05, 1, 0.05)),
  ([active], met) => met && !!active[0] && !!active[1] && active.filter(Boolean).length === 2,
);

export const mount: LabMount = (stage, env) => {
  let active = initial.slice(),
    angle = 0,
    p = 0.5;
  bind(
    stage,
    settings,
    () => [active, angle, p],
    (v) => {
      [active, angle, p] = v;
    },
  );
  const direction = parameter(
    "Rotate A",
    0,
    359,
    1,
    angle,
    (v) => {
      angle = v;
      ui.paint();
    },
    (v) => `${v}°`,
  );
  const density = parameter(
    "Activity rate",
    0.05,
    1,
    0.05,
    p,
    (v) => {
      p = v;
      ui.paint();
    },
    (v) => pct(v),
  );
  const ui = exhibit(stage, env, () => picture(active, angle, p, true), {
    press: (key) => {
      const i = Number(key);
      active[i] = !active[i];
      ui.paint();
    },
    drag: (x, y) => {
      const raw = (Math.round((Math.atan2(x - 0.5, 0.5 - y) * 180) / Math.PI) + 360) % 360;
      const opposite = Array.from({ length: 4 }, (_, i) => ((i + 1) * 72 + 180) % 360).find(
        (v, i) => active[i + 1] && Math.abs(v - raw) <= 3,
      );
      const next = opposite ?? raw;
      if (angle === next) return;
      angle = next;
      direction.set(angle);
      ui.paint();
    },
  });
  stage.append(
    actions(
      button(
        "All on",
        () => {
          active.fill(true);
          ui.paint();
        },
        true,
      ),
      button("Only A", () => {
        active.fill(false);
        active[0] = true;
        ui.paint();
      }),
      button("Reset", () => {
        active = initial.slice();
        angle = 0;
        p = 0.5;
        direction.set(0);
        density.set(p);
        ui.paint();
      }),
    ),
    actions(direction.element, density.element),
  );
  return ui.close;
};
