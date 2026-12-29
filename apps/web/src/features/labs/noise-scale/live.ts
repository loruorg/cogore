import { drag, part } from "../kit/plot";
import { predict } from "../kit/predict";
import { between, bind, challenge, fields } from "../kit/state";
import type { LabMount } from "../lab";
import { cost } from "./model";
import { picture, still } from "./still";
export const settings = challenge(fields(between(0, 8)), ([i]) => {
  const q = cost(i);
  return q.steps <= 1500 && q.tokens < 8e8;
});

export const mount: LabMount = (stage, env) => {
  stage.innerHTML = still();
  const panel = part(stage, "[data-picture]");
  const input = part<HTMLInputElement>(stage, "input");
  input.disabled = false;
  let last = input.valueAsNumber;
  bind(
    stage,
    settings,
    () => [input.valueAsNumber],
    (v) => {
      [input.valueAsNumber] = v;
    },
    () =>
      `At ${cost(input.valueAsNumber).batch.toLocaleString("en-US")} tokens per batch, training takes ${cost(input.valueAsNumber).steps} steps on average.`,
  );
  function update() {
    const i = input.valueAsNumber;
    input.setAttribute("aria-valuetext", `${cost(i).batch.toLocaleString("en-US")} tokens`);
    panel.innerHTML = picture(i);
    if (!env.calm && i !== last) {
      const delta = (last - i) * 7;
      const beam = panel.querySelector("[data-beam]");
      beam?.animate([{ transform: `skewY(${Math.atan(delta / 104)}rad)` }, { transform: "none" }], {
        duration: 180,
        easing: "ease-out",
      });
      const groups = panel.querySelectorAll("g");
      groups.forEach((g, j) => {
        g.animate([{ translate: `0 ${j ? delta : -delta}px` }, { translate: "0 0" }], {
          duration: 180,
          easing: "ease-out",
        });
      });
    }
    last = i;
  }
  drag(panel, env, (a, _b, target) => {
    if (!target.closest("svg")) return;
    const move = (x: number) => {
      const next = Math.round(8 * x);
      if (next === last) return;
      input.valueAsNumber = next;
      update();
    };
    move(a);
    return move;
  });
  input.oninput = update;
  update();
  predict(
    stage,
    input,
    4,
    "At 256,000 tokens per batch, how many steps do you expect?",
    ["1,000", "2,000", "4,000"],
    () => cost(input.valueAsNumber).steps.toLocaleString("en-US"),
  );
  return () => stage.replaceChildren();
};
