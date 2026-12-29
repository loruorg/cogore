import { h } from "../kit/dom";
import { grip, instrument } from "../kit/gauge";
import { loop } from "../kit/motion";
import { predict } from "../kit/predict";
import { between, bind, challenge, fields } from "../kit/state";
import type { LabMount } from "../lab";
import { chunk, initial } from "./model";
import { draw } from "./still";
export const settings = challenge(fields(between(64, 2048, 64)), ([amount]) => {
  const { ttft, gap } = chunk(amount);
  return ttft <= 175 && gap < 22;
});

export const mount: LabMount = (stage, env) => {
  let amount = initial;
  bind(
    stage,
    settings,
    () => [amount],
    (v) => {
      [amount] = v;
    },
  );
  const ui = instrument(stage, env, () => draw(amount));
  let pulse = ui.picture.querySelector<HTMLElement>(".lab-chunk-budget-time");
  let ms = chunk(amount).ttft;
  const handle = grip("Prompt tokens per step", 64, 2048, 64, amount, (n) => {
    amount = n;
    ms = chunk(amount).ttft;
    ui.update();
    pulse = ui.picture.querySelector<HTMLElement>(".lab-chunk-budget-time");
  });
  handle.className = "lab-chunk-budget-handle";
  ui.panel.append(handle);
  stage.append(
    h(
      "p",
      { class: "lab-chunk-budget-note" },
      "Each step takes 4 ms plus 32 μs per token. Each pulse gives one token to each of the 32 active replies.",
    ),
  );
  const clock = loop(ui.picture, env, (_, time) => {
    if (!env.calm && pulse)
      pulse.style.setProperty("--cursor", `${Math.min(1, ((time * 50) % (ms + 25)) / ms) * 100}%`);
  });
  predict(
    stage,
    handle,
    256,
    "At 256 prompt tokens per step, what is the longest gap?",
    ["8 ms", "13 ms", "38 ms"],
    () => `${Math.round(chunk(amount).gap)} ms`,
  );
  return () => {
    clock.play(false);
    ui.stop();
  };
};
