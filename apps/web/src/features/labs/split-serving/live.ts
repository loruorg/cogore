import { slider } from "../kit/controls";
import { h } from "../kit/dom";
import { grip, instrument } from "../kit/gauge";
import { loop } from "../kit/motion";
import { predict } from "../kit/predict";
import { between, bind, challenge, fields } from "../kit/state";
import type { LabMount } from "../lab";
import { gpus, initial, serve } from "./model";
import { draw } from "./still";
export const settings = challenge(
  fields(between(1, gpus - 1), between(4, 40)),
  ([prefill, bandwidth]) => bandwidth <= 22 && serve({ prefill, bandwidth }).latency < 345,
);

export const mount: LabMount = (stage, env) => {
  const state = { ...initial };
  bind(
    stage,
    settings,
    () => [state.prefill, state.bandwidth],
    (v) => {
      [state.prefill, state.bandwidth] = v;
    },
  );
  const ui = instrument(stage, env, () => draw(state));
  let packets = ui.picture.querySelectorAll("[data-packet]");
  let time = serve(state).transferMs;
  const refresh = () => {
    ui.update();
    packets = ui.picture.querySelectorAll("[data-packet]");
    time = serve(state).transferMs;
  };
  const split = grip("GPUs for prefill", 1, gpus - 1, 1, state.prefill, (n) => {
    state.prefill = n;
    refresh();
  });
  split.className = "lab-split-serving-handle";
  const link = slider({
    label: "Link speed",
    min: 4,
    max: 40,
    step: 1,
    value: state.bandwidth,
    text: (n) => `${n} GB/s`,
    onInput(n) {
      state.bandwidth = n;
      refresh();
    },
  });
  ui.panel.append(split);
  stage.append(
    link.element,
    h(
      "p",
      { class: "lab-split-serving-note" },
      "Each request moves 512 MiB of KV data. One GPU handles one request at a time.",
    ),
  );
  let phase = 0;
  const clock = loop(ui.picture, env, (dt) => {
    phase = (phase + (dt * 10) / time) % 1;
    for (const [i, p] of packets.entries()) {
      p.setAttribute("transform", `translate(${40 + 560 * ((phase + i / 4) % 1)} 214)`);
    }
  });
  predict(
    stage,
    split,
    5,
    "With 5 GPUs for prefill, what limits the rate?",
    ["Prefill", "Link", "Decode"],
    () => serve(state).bottleneck ?? "",
  );
  return () => {
    clock.play(false);
    ui.stop();
  };
};
