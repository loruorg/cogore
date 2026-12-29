import { controls, slider, toggle } from "../kit/controls";
import { h } from "../kit/dom";
import { grip, instrument } from "../kit/gauge";
import { between, bind, challenge, fields, flag } from "../kit/state";
import type { LabMount } from "../lab";
import { initial, quantize } from "./model";
import { draw } from "./still";
export const settings = challenge(
  fields(between(2.5, 10, 0.1), between(25, 100), flag),
  ([peak, clip, perChannel]) => {
    const q = quantize({ peak, clip, perChannel });
    return peak === 9 && !q.clipped && q.mse < 0.04;
  },
);

export const mount: LabMount = (stage, env) => {
  const state = { ...initial };
  bind(
    stage,
    settings,
    () => [state.peak, state.clip, state.perChannel],
    (v) => {
      [state.peak, state.clip, state.perChannel] = v;
    },
  );
  const ui = instrument(stage, env, () => draw(state));
  const peak = grip("Outlier weight in channel C", 2.5, 10, 0.1, state.peak, (n) => {
    state.peak = n;
    ui.update();
  });
  peak.className = "lab-quantize-weights-handle";
  const clip = slider({
    label: "Range kept",
    min: 25,
    max: 100,
    step: 1,
    value: state.clip,
    text: (n) => `${n}%`,
    onInput(n) {
      state.clip = n;
      ui.update();
    },
  });
  const local = toggle({
    label: "Scale per channel",
    value: state.perChannel,
    onInput(v) {
      state.perChannel = v;
      ui.update();
    },
  });
  ui.panel.append(peak);
  stage.append(
    controls(clip.element, local.element),
    h(
      "p",
      { class: "lab-quantize-weights-note" },
      "Dots are input weights. Squares show the nearest 4-bit values from −7 to +7 times the step.",
    ),
  );
  return ui.stop;
};
