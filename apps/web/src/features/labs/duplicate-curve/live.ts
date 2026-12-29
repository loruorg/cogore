import { segments } from "../kit/controls";
import { drag, part } from "../kit/plot";
import { bind, challenge, fields, oneOf } from "../kit/state";
import type { LabMount } from "../lab";
import { bands, midpoint, probability, scores } from "./model";
import { picture, still } from "./still";
export const settings = challenge(
  fields(oneOf(...bands)),
  ([bands]) =>
    probability(scores[0] ?? 0, bands) > 0.5 && probability(scores[1] ?? 0, bands) < 0.001,
);

export const mount: LabMount = (stage, env) => {
  stage.innerHTML = still();
  const panel = part(stage, "[data-picture]");

  let selected = 4;
  const choose = (b: number) => {
    if (b === selected) return;
    selected = b;
    const prior = [...panel.querySelectorAll<HTMLElement>("[data-track] i")].map(
      (node) => node.style.transform,
    );
    panel.innerHTML = picture(b);
    selector.set(String(b));
    if (!env.calm)
      panel.querySelectorAll<HTMLElement>("[data-track] i").forEach((node, i) => {
        node.animate([{ transform: prior[i] ?? "none" }, { transform: node.style.transform }], {
          duration: 240,
          easing: "ease-out",
        });
      });
  };
  const selector = segments({
    label: "Bands",
    choices: bands.map((b) => ({ value: String(b), label: String(b) })),
    value: "4",
    onInput: (value) => choose(Number(value)),
  });
  part(stage, ".lab-segments").replaceWith(selector.element);
  bind(
    stage,
    settings,
    () => [selected],
    (v) => {
      choose(v[0]);
    },
    () =>
      `With ${selected} bands, the chance of a match reaches 50% at ${(midpoint(selected) * 100).toFixed(1)}% overlap.`,
  );
  drag(panel, env, (x, _y, target) => {
    if (!target.closest("[data-bands]")) return;
    const move = (u: number) => choose(bands[Math.round(u * (bands.length - 1))] ?? 4);
    move(x);
    return move;
  });
  return () => stage.replaceChildren();
};
