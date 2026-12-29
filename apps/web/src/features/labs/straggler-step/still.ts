import { diagram, label } from "../kit/diagram";
import { percent } from "../kit/format";
import { barrier } from "./model";
export const finish = (ms: number) => 34 + ms * 1.35;
export function view(nodes: number, slow: number, print = false) {
  const { tail, mean, wait } = barrier(nodes, slow);
  const x = finish(slow);
  let art =
    label(0, 16, "Four ranks without jitter", "start", "var(--silk-muted)") +
    label(317, 16, `${slow} ms`, "end");
  art += `<path d="M${x} 29V155" stroke="var(--silk)" stroke-width="2"/>`;
  for (let i = 0; i < 4; i++) {
    const y = 39 + i * 34;
    const end = finish(i === 2 ? slow : 100);
    art +=
      label(0, y + 5, `R${i}`, "start") +
      `<path d="M34 ${y}H304" stroke="var(--border)" stroke-width="7" stroke-linecap="round"/><path d="M34 ${y}H${end}" stroke="var(--silk)" stroke-width="2"/><path d="M${end} ${y}H${x}" stroke="var(--hot)" stroke-dasharray="3 4" stroke-width="5"/><circle data-runner="${i}" cx="${end}" cy="${y}" r="6" stroke="var(--mask-raised)" stroke-width="2"/>`;
    if (i === 2)
      art += `<circle cx="${x}" cy="${y}" r="12" stroke="var(--mask-raised)" stroke-width="2"/><path d="M${x - 3} ${y - 5}v10m5 -10v10" stroke="var(--mask-raised)" stroke-width="2" data-handle/>`;
  }
  // The solid barrier is for this example. The dashed one includes the
  // chance of a late peer across all ranks.
  const expected = finish(mean);
  art += `<path d="M${expected} 29V174" stroke="var(--silk-muted)" stroke-dasharray="3 4" stroke-width="1.6"/><path d="M${expected - 5} 169h10l-5 7Z"/>`;
  art += label(expected - 10, 177, "Mean with jitter", "end");
  for (const ms of [0, 50, 100, 150, 200])
    art += label(finish(ms), 202, ms === 0 ? "0 ms" : ms, "middle", "var(--silk-muted)");
  return diagram(
    "straggler-step",
    art,
    `Four example ranks. Rank 2 holds the others for ${slow - 100} ms without jitter. Means include all ${nodes} ranks.`,
    [
      ["Any jitter", percent(tail, 1)],
      ["Mean step", `${mean.toFixed(1)} ms`],
      ["Idle time", percent(wait, 1)],
    ],
    `Other ranks take 100 ms. Each has a 1% chance to need 160 ms. ${wait < 0.05 ? (nodes === 4 ? "Try more ranks." : "Largest group that fits.") : slow > 100 ? "Shorten R2 first." : "Try fewer ranks."}`,
    nodes === 8 && wait < 0.05,
    print
      ? "With R2 at 100 ms, eight ranks lose less than 5% of GPU time. With 512 ranks, at least one rank takes 160 ms in more than 99% of steps. The whole group waits."
      : "",
  );
}
export const still = () => view(512, 100, true);
