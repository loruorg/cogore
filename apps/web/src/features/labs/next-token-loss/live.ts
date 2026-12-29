import { button, controls, slider } from "../kit/controls";
import { curve } from "../kit/curve";
import { h } from "../kit/dom";
import { predict } from "../kit/predict";
import { between, bind, challenge, fields, list } from "../kit/state";
import type { LabMount } from "../lab";
import { gradient, lossOf, softmax, start, target } from "./model";
import { picture } from "./still";

export const settings = challenge(
  fields(list(between(-100, 100, 0), 5)),
  ([scores]) => (scores[target] ?? Infinity) <= 4 && lossOf(softmax(scores)) < 0.06,
);

export const mount: LabMount = (stage, env) => {
  let scores: number[] = [...start];
  bind(
    stage,
    settings,
    () => [scores],
    (v) => {
      [scores] = v;
    },
    () =>
      `The chance of “disk” is ${((softmax(scores)[target] ?? 0) * 100).toFixed(1)}% for a loss of ${lossOf(softmax(scores)).toFixed(3)} nats.`,
  );
  const plot = h("div", { role: "status" });
  const draw = () => {
    const previous = [...plot.querySelectorAll<HTMLElement>("i")].map((el) => el.style.transform);
    plot.innerHTML = picture(scores);
    if (!env.calm && previous.length)
      plot.querySelectorAll<HTMLElement>("i").forEach((el, i) => {
        el.animate([{ transform: previous[i] ?? "none" }, { transform: el.style.transform }], {
          duration: 200,
          easing: "ease-out",
        });
      });
    step.disabled = lossOf(softmax(scores)) < 0.001 || (scores[target] ?? 0) >= 8;
  };
  const score = slider({
    label: "Score of disk",
    min: -6,
    max: 8,
    step: 0.1,
    value: scores[target] ?? 0,
    text: (v) => v.toFixed(1),
    onInput(v) {
      scores[target] = v;
      draw();
    },
  });
  const step = button(
    "Take a step",
    () => {
      gradient(softmax(scores)).forEach((pull, i) => {
        scores[i] = (scores[i] ?? 0) - pull;
      });
      score.set(scores[target] ?? 0);
      refresh();
      draw();
    },
    true,
  );
  const reset = button("Reset", () => {
    scores.splice(0, scores.length, ...start);
    score.set(start[target]);
    refresh();
    draw();
  });
  stage.append(plot, controls(step, reset));
  const refresh = curve(
    stage,
    score,
    (v) => softmax(scores.map((s, i) => (i === target ? v : s)))[target] ?? 0,
    (v) => `${(v * 100).toFixed(1)}%`,
  );
  draw();
  predict(
    stage,
    score.element,
    4,
    "Set the score of “disk” to 4. How likely is it?",
    ["45%", "70%", "85%"],
    () => `${Math.round((softmax(scores)[target] ?? 0) * 100)}%`,
  );
  return () => stage.replaceChildren();
};
