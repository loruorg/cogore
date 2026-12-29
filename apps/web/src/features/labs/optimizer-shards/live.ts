import { segments } from "../kit/controls";
import { surface } from "../kit/diagram";
import { clamp } from "../kit/motion";
import { between, bind, challenge, fields, oneOf } from "../kit/state";
import type { LabMount } from "../lab";
import { memory } from "./model";
import { view } from "./still";
export const settings = challenge(
  fields(between(0, 3), oneOf(2, 4, 8)),
  ([level, ranks]) => ranks === 4 && memory(level, ranks).total === memory(3, ranks).total,
);

export const mount: LabMount = (stage, env) => {
  let level = 1,
    ranks = 8;
  bind(
    stage,
    settings,
    () => [level, ranks],
    (v) => {
      [level, ranks] = v;
    },
  );
  const { panel, dials, stop } = surface(stage, env, ({ x }) => {
    const s = clamp(Math.floor((x - 84) / 58.5), 0, 3);
    if (s !== level) {
      level = s;
      mode.set(String(s));
      draw();
    }
  });
  const draw = () => {
    panel.innerHTML = view(level, ranks);
  };
  const mode = segments({
    label: "ZeRO stage",
    value: String(level),
    choices: ["0", "1", "2", "3"].map((value) => ({ label: value, value })),
    onInput: (v) => {
      level = Number(v);
      draw();
    },
  });
  const group = segments({
    label: "Ranks",
    value: String(ranks),
    choices: ["2", "4", "8"].map((value) => ({ label: value, value })),
    onInput: (v) => {
      ranks = Number(v);
      draw();
    },
  });
  dials.append(mode.element, group.element);
  draw();
  return stop;
};
