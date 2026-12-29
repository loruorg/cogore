import { bad, frame, good, ink, metrics, sign, snapshot, target } from "../environment-loop/view";
import { initial, normalize } from "./model";
export function picture(rewards: boolean[], live = false) {
  const { count, mean, sigma, advantage } = normalize(rewards);
  const items = advantage
    .map((a, i) => {
      const selected = !!rewards[i];
      const mark = `<span data-stick style="--amount:${Math.abs(a) * 26}px;--tone:${a > 0 ? good : a < 0 ? bad : ink}"><i></i><b>${selected ? "✓" : "×"}</b></span>`;
      return target(
        live,
        String(i),
        `Answer ${i + 1}, ${selected ? "correct" : "incorrect"}, advantage ${sign(a)}`,
        `<strong>${String.fromCharCode(65 + i)}</strong>${mark}<span>${sign(a)}</span>`,
        `data-vote aria-pressed="${selected}"`,
      );
    })
    .join("");
  return frame(
    "lab-group-advantage-scene",
    `<div data-answers>${items}</div>`,
    metrics(["Correct", `${count} / 8`], ["Mean", mean.toFixed(3)], ["Group SD", sigma.toFixed(3)]),
    count === 1
      ? "✓ The only correct answer gets +2.65. It is seven times as far from the mean as each error."
      : !sigma
        ? "All eight rewards agree. There is no relative advantage. Change one answer."
        : "Each push is the reward minus the mean, divided by the group standard deviation. Turn a check into a cross.",
    count === 1,
  );
}
export const still = () =>
  snapshot(
    picture(initial.map((_, i) => i === 2)),
    "A correct answer earns 1. An error earns 0. With one correct answer the mean is 0.125. With eight correct answers every push is zero.",
  );
