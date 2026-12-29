import { frame, metrics, pct, snapshot, target } from "../environment-loop/view";
import { batch, initial } from "./model";

const names = ["Easy", "Mid", "Hard"];
export function picture(tasks: number[], size: number, seed: number, live = false) {
  const { groups, rate, signal, observed } = batch(tasks, size, seed);
  const tiles = groups
    .map((g, i) => {
      const dots = g.answers.map((pass) => `<i ${pass ? "data-pass" : ""}></i>`).join("");
      return target(
        live,
        String(i),
        `Task ${i + 1}, ${names[tasks[i] ?? 0]}, ${pct(g.p)} pass rate. Change difficulty`,
        `<span>${names[tasks[i] ?? 0]}</span><b>${pct(g.p)}</b><span data-samples>${dots}</span><span data-result>${g.contrast ? "✓ Mixed" : "Same"}</span>`,
        `data-group ${g.contrast ? "data-mixed" : ""}`,
      );
    })
    .join("");
  const text =
    signal >= 0.75
      ? "✓ At least 75% are mixed on average. Draw another batch to see how much one batch can vary."
      : size === 2
        ? "With two answers the best possible mix is 50%. Increase the group size."
        : "Tap a task to change its pass rate. Solid dots pass. A group needs both outcomes to give a relative signal.";
  return frame(
    "lab-difficulty-band-scene",
    `<div data-tasks>${tiles}</div>`,
    metrics(
      ["Pass rate", pct(rate, 1)],
      ["Mean mixed", pct(signal, 1)],
      ["This batch", `${observed} / 8`],
    ),
    text,
    signal >= 0.75,
  );
}
export const still = () =>
  snapshot(
    picture(initial, 4, 21),
    "Four independent answers per task give a mixed group 87.5% of the time at a 50% pass rate. At a 98% pass rate, only 7.8% of groups are mixed.",
  );
