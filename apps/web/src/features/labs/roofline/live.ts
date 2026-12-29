import { segments, slider } from "../kit/controls";
import { surface } from "../kit/diagram";
import { clamp } from "../kit/motion";
import { redraw } from "../kit/redraw";
import { between, bind, challenge, fields, oneOf } from "../kit/state";
import type { LabMount } from "../lab";
import { bandwidth, type Kernel, peak } from "./model";
import { px, view } from "./still";
export const settings = challenge(
  fields(between(1, 512), oneOf("attention", "projection")),
  ([, kernel], met) => met && kernel === "attention",
);

export const mount: LabMount = (stage, env) => {
  let batch = 16,
    kernel: Kernel = "projection";
  bind(
    stage,
    settings,
    () => [batch, kernel],
    (v) => {
      [batch, kernel] = v;
    },
  );
  const { panel, dials, stop } = surface(stage, env, ({ x }) => {
    const knee = peak / bandwidth;
    const snap = Math.abs(x - px(knee)) <= 3;
    const intensity = snap ? knee : Math.min(512, 2 ** ((x - 44) / 24 - 1));
    const v = clamp(
      (snap ? Math.ceil : Math.round)(
        intensity / (1 - intensity / (kernel === "projection" ? 2048 : 4096)),
      ),
      1,
      512,
    );
    if (batch !== v) {
      batch = v;
      size.set(v);
      draw();
    }
  });
  const draw = () => {
    redraw(panel, view(batch, kernel), env);
  };
  const size = slider({
    label: "Batch size",
    fine: true,
    min: 1,
    max: 512,
    step: 1,
    value: batch,
    text: String,
    onInput: (v) => {
      batch = v;
      draw();
    },
  });
  const op = segments<Kernel>({
    label: "BF16 kernel",
    value: kernel,
    choices: [
      { value: "projection", label: "Projection" },
      { value: "attention", label: "Attention" },
    ],
    onInput: (v) => {
      kernel = v;
      draw();
    },
  });
  dials.append(size.element, op.element);
  draw();
  return stop;
};
