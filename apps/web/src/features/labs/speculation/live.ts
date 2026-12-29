import { controls, slider } from "../kit/controls";
import { h } from "../kit/dom";
import { grip, instrument } from "../kit/gauge";
import { predict } from "../kit/predict";
import { between, bind, challenge, fields } from "../kit/state";
import type { LabMount } from "../lab";
import { initial, maxDraft, verify } from "./model";
import { draw } from "./still";

export const settings = challenge(
  fields(between(1, maxDraft), between(0, 100), between(1, 10, 0.5)),
  ([length, rate, draftMs]) =>
    rate === 85 && length <= 5 && verify({ length, rate, draftMs }).speed > 3,
);

export const mount: LabMount = (stage, env) => {
  const state = { ...initial };
  bind(
    stage,
    settings,
    () => [state.length, state.rate, state.draftMs],
    (v) => {
      [state.length, state.rate, state.draftMs] = v;
    },
  );
  const ui = instrument(stage, env, () => draw(state));
  const last = grip("Draft length in tokens", 1, maxDraft, 1, state.length, (n) => {
    state.length = n;
    ui.update();
  });
  last.className = "lab-speculation-grip";
  const accept = slider({
    label: "Acceptance per token",
    min: 0,
    max: 100,
    step: 1,
    value: state.rate,
    text: (n) => `${n}%`,
    onInput(n) {
      state.rate = n;
      ui.update();
    },
  });
  const cost = slider({
    label: "Time per draft token",
    min: 1,
    max: 10,
    step: 0.5,
    value: state.draftMs,
    text: (n) => `${n} ms`,
    onInput(n) {
      state.draftMs = n;
      ui.update();
    },
  });
  ui.panel.append(last);
  stage.append(
    controls(accept.element, cost.element),
    h(
      "p",
      { class: "lab-speculation-note" },
      "A longer branch means a higher chance of the first rejection there. Verification takes 20 ms plus 0.5 ms per draft token.",
    ),
  );
  predict(
    stage,
    accept.element,
    0,
    "If no draft token passes, what speed do you get?",
    ["0.73×", "1×", "1.38×"],
    () => `${verify(state).speed.toFixed(2)}×`,
  );
  return ui.stop;
};
