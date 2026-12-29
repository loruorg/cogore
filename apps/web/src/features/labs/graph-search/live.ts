import { actions, button, check, exhibit, parameter } from "../environment-loop/view";
import { clamp } from "../kit/motion";
import { between, bind, challenge, fields, oneOf } from "../kit/state";
import type { LabMount } from "../lab";
import { initial, recall } from "./model";
import { picture } from "./still";
export const settings = challenge(
  fields(between(10, 296), between(10, 205), between(0, 14), oneOf(1, 4)),
  ([, , hops, width], met) => met && hops <= 10 && recall(hops, width) === 1,
);

export const mount: LabMount = (stage, env) => {
  const q = { ...initial };
  let hops = 1,
    width = 1;
  bind(
    stage,
    settings,
    () => [q.x, q.y, hops, width],
    (v) => {
      [q.x, q.y, hops, width] = v;
    },
  );
  const x = parameter("Query x", 10, 296, 1, q.x, (v) => {
    q.x = v;
    ui.paint();
  });
  const y = parameter("Query y", 10, 205, 1, q.y, (v) => {
    q.y = v;
    ui.paint();
  });
  const ui = exhibit(stage, env, () => picture(q, hops, width), {
    drag: (a, b) => {
      q.x = clamp(Math.round(a * 306), 10, 296);
      q.y = clamp(Math.round(b * 215), 10, 205);
      x.set(q.x);
      y.set(q.y);
      ui.paint();
    },
  });
  const many = check("Keep four paths", width === 4, (v) => {
    ui.stop();
    width = v ? 4 : 1;
    hops = 0;
    ui.paint();
  });
  stage.append(
    actions(
      button(
        "Walk graph",
        () => {
          hops = 0;
          ui.play(14, 0.12, () => {
            hops++;
          });
        },
        true,
      ),
      button("One hop", () => {
        ui.stop();
        hops = hops >= 14 ? 0 : hops + 1;
        ui.paint();
      }),
      many,
    ),
    actions(x.element, y.element),
  );
  return ui.close;
};
