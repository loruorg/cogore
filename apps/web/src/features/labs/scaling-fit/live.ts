import { outcome, part } from "../kit/plot";
import { bind, challenge, checked, fields, flag, list } from "../kit/state";
import type { LabMount } from "../lab";
import { fit, runs, target, truth } from "./model";
import { picture, start, still } from "./still";

export const settings = challenge(
  checked(fields(list(flag, 6)), ([items]) => items.filter(Boolean).length >= 2),
  ([active]) => {
    const selected = runs.filter((_, i) => active[i]);
    return (
      selected.length === 3 && Math.abs(fit(selected).predict(target).loss - truth(target)) < 0.02
    );
  },
);

export const mount: LabMount = (stage, env) => {
  stage.innerHTML = still();
  const legend = part(stage, ".lab-scaling-fit-key span");
  let active = [...start];
  const panel = part(stage, "[data-picture]");
  const buttons = stage.querySelectorAll<HTMLButtonElement>("[aria-pressed]");
  const draw = () => {
    panel.innerHTML = picture(active);
    buttons.forEach((button, i) => {
      button.setAttribute("aria-pressed", String(active[i]));
    });
    if (!env.calm)
      panel
        .querySelector("path[fill]")
        ?.animate([{ opacity: 0.5 }, { opacity: 0.15 }], { duration: 280, easing: "ease-out" });
  };
  buttons.forEach((button, i) => {
    button.disabled = false;
    const run = runs[i];
    const show = () => {
      if (run) legend.textContent = `${run.compute}× · ${run.loss.toFixed(3)} nats`;
    };
    button.onfocus = show;
    button.onpointerenter = show;
    button.onclick = () => {
      if (active[i] && active.filter(Boolean).length <= 2) {
        part(panel, "[data-note]").outerHTML = outcome(false, "Keep two runs to fit a slope.");
        return;
      }
      active[i] = !active[i];
      draw();
    };
  });
  bind(
    stage,
    settings,
    () => [active],
    (v) => {
      [active] = v;
      draw();
    },
    () =>
      `With ${active.filter(Boolean).length} runs, the forecast is ${fit(
        runs.filter((_, i) => active[i]),
      )
        .predict(target)
        .loss.toFixed(3)} nats.`,
  );
  const all = part<HTMLButtonElement>(stage, ".lab-scaling-fit-actions button");
  const reset = part<HTMLButtonElement>(stage, ".lab-scaling-fit-actions button:last-child");
  all.disabled = false;
  reset.disabled = false;
  all.onclick = () => {
    legend.textContent = "Floor 1.6 · 4% log noise";
    active.fill(true);
    draw();
  };
  reset.onclick = () => {
    legend.textContent = "Floor 1.6 · 4% log noise";
    active.splice(0, active.length, ...start);
    draw();
  };
  return () => stage.replaceChildren();
};
