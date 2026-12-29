import { h } from "../kit/dom";
import { grip, instrument } from "../kit/gauge";
import { loop } from "../kit/motion";
import { predict } from "../kit/predict";
import { between, bind, challenge, fields } from "../kit/state";
import type { LabMount } from "../lab";
import { initial, maxRate, queue } from "./model";
import { draw } from "./still";

export const settings = challenge(fields(between(1, maxRate)), ([rate]) => {
  const q = queue(rate);
  return q.goodput > 34.5 && q.p99 < 400;
});

export const mount: LabMount = (stage, env) => {
  let rate = initial;
  bind(
    stage,
    settings,
    () => [rate],
    (v) => {
      [rate] = v;
    },
    () =>
      queue(rate).stable
        ? `At ${rate} ${rate === 1 ? "request" : "requests"}/s, 99% finish in ${Math.round(queue(rate).p99)} ms.`
        : `At ${rate} requests/s the queue has no stable length.`,
  );
  const ui = instrument(stage, env, () => draw(rate));
  let job = ui.picture.querySelector<SVGElement>("[data-job]");
  let state = queue(rate);
  const clock = loop(stage, env, (_, time) => {
    if (!job) return;
    const waiting = Math.min(11, Math.ceil(state.mean) - 1);
    const share = env.calm ? 1 : (time / (1 + waiting / 10)) % 1;
    job.style.transform = `translateX(${(40 + waiting * 21) * share - waiting * 21}px)`;
  });
  clock.play(state.stable);
  const slider = grip("Incoming requests per second", 1, maxRate, 1, rate, (n) => {
    rate = n;
    state = queue(rate);
    ui.update();
    job = ui.picture.querySelector<SVGElement>("[data-job]");
    clock.play(state.stable);
  });
  slider.className = "lab-load-latency-handle";
  ui.panel.append(slider);
  stage.append(
    h(
      "p",
      { class: "lab-load-latency-note" },
      "One server. Arrivals follow a Poisson process. Mean service time is 20 ms. Each block is one request, up to 12.",
    ),
  );
  predict(
    stage,
    slider,
    49,
    "At 49 requests/s, how long until 99% finish?",
    ["94 ms", "460 ms", "4.6 s"],
    () => `${(queue(rate).p99 / 1000).toFixed(1)} s`,
  );
  return ui.stop;
};
