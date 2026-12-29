import { short } from "../kit/format";
import { part } from "../kit/plot";
import { between, bind, challenge, fields } from "../kit/state";
import type { LabMount } from "../lab";
import { point } from "./model";
import { at, picture, still } from "./still";
export const settings = challenge(
  fields(between(0, 100)),
  ([i], met) => met && point(at(i)).inference < 5e9,
);

export const mount: LabMount = (stage, env) => {
  stage.innerHTML = still();
  const control = part<HTMLInputElement>(stage, "input");
  const panel = part(stage, "[data-picture]");
  control.disabled = false;
  bind(
    stage,
    settings,
    () => [control.valueAsNumber],
    (v) => {
      [control.valueAsNumber] = v;
    },
    () => {
      const { n, loss } = point(at(control.valueAsNumber));
      return `At ${short(n)} parameters, loss is ${loss.toFixed(4)} nats.`;
    },
  );
  function draw() {
    const step = control.valueAsNumber;
    control.setAttribute("aria-valuetext", `${short(at(step))} parameters`);
    panel.innerHTML = picture(step);
  }
  control.oninput = draw;
  draw();
  if (!env.calm)
    part(panel, "i").animate(
      [{ transform: "translate(-50%,-50%) scale(1.6)" }, { transform: "translate(-50%,-50%)" }],
      { duration: 320, easing: "ease-out" },
    );
  return () => stage.replaceChildren();
};
