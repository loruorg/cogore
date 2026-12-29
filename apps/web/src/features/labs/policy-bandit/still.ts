import {
  faint,
  frame,
  ink,
  label,
  metrics,
  pct,
  snapshot,
  svg,
  target,
} from "../environment-loop/view";
import { sample } from "./model";

export function picture(n: number, bestB: boolean, live = false) {
  const raw = sample(n, false, bestB),
    center = sample(n, true, bestB);
  const chance = (p: number) => (bestB ? p : 1 - p);
  const y = (p: number) => 174 - 156 * p;
  const curve = (run: typeof raw, dashes: boolean) => {
    const samples = run.history.slice(-30).map((step) => chance(step.p));
    samples.push(chance(run.p));
    const points = samples.map((p, i) => `${40 + 8.5 * i},${y(p)}`).join(" ");
    const x = 40 + (samples.length - 1) * 8.5;
    return `<polyline points="${points}" fill="none" stroke="${dashes ? faint : ink}" stroke-width="3.5" ${dashes ? 'stroke-dasharray="5 4"' : ""}/><circle data-travel="${dashes ? "raw" : "mean"}" cx="${x}" cy="${y(chance(run.p))}" r="6" fill="${dashes ? faint : ink}" stroke="var(--mask-raised)" stroke-width="1.5"/>`;
  };
  const graph = svg(
    316,
    194,
    "Probability of the better action after each draw. The dashed line uses no baseline.",
    [0.1, 0.5, 0.9]
      .map(
        (v) =>
          label(17, y(v) + 5, pct(v), 14, faint) +
          `<path d="M40 ${y(v)}H308" stroke="var(--copper)" stroke-dasharray="2 5"/>`,
      )
      .join("") +
      curve(raw, true) +
      curve(center, false) +
      label(166, 188, `Draws ${Math.max(0, n - 30)} to ${n}`, 14, faint),
  );
  const choices = ["A", "B"]
    .map((id, i) =>
      target(
        live,
        id,
        `Set ${id} to pay 3 points and restart`,
        `${id} pays ${Boolean(i) === bestB ? 3 : 1}`,
        `data-pick aria-pressed="${Boolean(i) === bestB}"`,
      ),
    )
    .join("");
  const pass = chance(center.p) > 0.9;
  return frame(
    "lab-policy-bandit-scene",
    `<div data-rewards>${choices}</div><p>Chance of ${bestB ? "B" : "A"} · Dashes show no baseline</p>${graph}`,
    metrics(
      ["No baseline", pct(chance(raw.p), 1)],
      ["Mean baseline", pct(chance(center.p), 1)],
      ["Draws", n],
    ),
    pass
      ? `✓ The better action exceeds 90%. Gradient variance is ${center.variance.toFixed(3)} with a baseline and ${raw.variance.toFixed(3)} without it.`
      : "Each line uses the same random numbers. A small reward can still reinforce a poor choice.",
    pass,
  );
}
export const still = () =>
  snapshot(
    picture(12, true),
    "At even odds, the mean baseline gives a change of +0.50 before the learning rate for either choice.",
  );
