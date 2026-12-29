import { controls, slider, toggle } from "../kit/controls";
import { h } from "../kit/dom";
import { grip, instrument } from "../kit/gauge";
import { between, bind, challenge, fields, flag, list } from "../kit/state";
import type { LabMount } from "../lab";
import { initial, tokens } from "./model";
import { draw } from "./still";

export const settings = challenge(
  fields(list(between(0, 4, 0.1), 6), between(0.1, 2, 0.1), between(0, 100), between(1, 100), flag),
  ([scores, , , , grammar], met) => met && !grammar && scores[1] === scores[2],
);

export const mount: LabMount = (stage, env) => {
  const state = { ...initial, scores: [...initial.scores] };
  bind(
    stage,
    settings,
    () => [state.scores, state.temperature, state.min, state.top, state.grammar],
    (v) => {
      [state.scores, state.temperature, state.min, state.top, state.grammar] = v;
    },
  );
  const ui = instrument(stage, env, () => draw(state));
  for (const [i, token] of tokens.entries()) {
    const score = grip(`Score of ${token}`, 0, 4, 0.1, state.scores[i] ?? 0, (n) => {
      state.scores[i] = n;
      ui.update();
    });
    score.className = "lab-sampler-handle";
    score.style.top = `${32 + i * 48}px`;
    ui.panel.append(score);
  }
  const dial = (
    key: "temperature" | "top" | "min",
    label: string,
    min: number,
    max: number,
    step = 1,
  ) =>
    slider({
      label,
      min,
      max,
      step,
      value: state[key],
      text: (n) => (key === "temperature" ? n.toFixed(1) : `${n}%`),
      onInput(n) {
        state[key] = n;
        ui.update();
      },
    }).element;
  const mask = toggle({
    label: "Boolean rule",
    value: state.grammar,
    onInput(v) {
      state.grammar = v;
      ui.update();
    },
  });
  const group = controls(
    dial("temperature", "Temperature", 0.1, 2, 0.1),
    dial("min", "Min-p", 0, 100),
    dial("top", "Top-p", 1, 100),
    mask.element,
  );
  group.className = "lab-sampler-controls";
  stage.append(
    group,
    h(
      "p",
      { class: "lab-sampler-note" },
      "Drag a dot to change a score. Gray shows the share after the rule. Min-p runs before top-p.",
    ),
  );
  return ui.stop;
};
