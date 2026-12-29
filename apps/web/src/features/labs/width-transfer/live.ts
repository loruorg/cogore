import { segments } from "../kit/controls";
import { part } from "../kit/plot";
import { bind, challenge, fields, flag, oneOf } from "../kit/state";
import type { LabMount } from "../lab";
import { best, rates, trial, widths } from "./model";
import { labels, layer, modes, result, still, units } from "./still";

export const settings = challenge(
  fields(oneOf(...rates), flag),
  ([rate, mup]) =>
    !mup &&
    trial(4096, rate / 1000, mup).change === 0.256 &&
    trial(256, rate / 1000, mup).change === 0.016,
);

export const mount: LabMount = (stage, env) => {
  stage.innerHTML = still();
  const buttons = stage.querySelectorAll<HTMLButtonElement>(".lab-width-transfer-layers button");
  const panel = part(stage, "[data-picture]");
  let rate = 0.5,
    mup = false;
  bind(
    stage,
    settings,
    () => [rate, mup],
    (v) => {
      [rate, mup] = v;
    },
    () =>
      `At width 4,096 the output changes by ${trial(4096, rate / 1000, mup).change.toFixed(3)}.`,
  );
  const base = segments({
    label: "Base rate × 0.001",
    value: String(rate),
    choices: rates.map((value, i) => ({ value: String(value), label: labels[i] ?? "" })),
    onInput: (value) => {
      rate = Number(value);
      draw();
    },
  });
  const rule = segments({
    label: "Update rule",
    value: mup ? "μP scaling" : "Standard",
    choices: modes.map((value) => ({ value, label: value })),
    onInput: (value) => {
      mup = value === "μP scaling";
      draw();
    },
  });
  part(stage, "[data-plot-controls]").replaceChildren(base.element, rule.element);
  function draw() {
    buttons.forEach((button, i) => {
      const w = widths[i] ?? 256;
      const { local, change } = trial(w, rate / 1000, mup);
      const prior = part(button, "[data-sum]").getBoundingClientRect().x;
      button.innerHTML = layer(w, rate, mup);
      button.setAttribute(
        "aria-label",
        `Tune width ${w}. Each weight moves ${units(local * 1000)} times 0.001. Output change ${change.toFixed(3)}.`,
      );
      const bar = part(button, "[data-sum]");
      if (!env.calm && prior)
        bar.animate(
          [
            { transform: `translateX(${prior - bar.getBoundingClientRect().x}px)` },
            { transform: "none" },
          ],
          { duration: 250, easing: "ease-out" },
        );
    });
    panel.innerHTML = result(rate, mup);
  }
  buttons.forEach((button, i) => {
    button.disabled = false;
    button.onclick = () => {
      rate = best(widths[i] ?? 256, mup);
      base.set(String(rate));
      draw();
    };
  });
  draw();
  return () => stage.replaceChildren();
};
