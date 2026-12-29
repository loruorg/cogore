import { diagram, label } from "../kit/diagram";
import { memory } from "./model";

const gb = (v: number) => `${v} GB`;
export function view(stage: number, ranks: number, print = false) {
  const { weights, gradients, adam, total } = memory(stage, ranks);
  const span = 234 / ranks;
  let art = label(2, 16, "Rank", "start", "var(--silk-muted)");
  const groups = [
    ["Weights", 3],
    ["Gradients", 2],
    ["Adam", 1],
  ] as const;
  groups.forEach(([name, cut], row) => {
    const y = 27 + row * 48;
    art += label(2, y + 25, name, "start");
    for (let rank = 0; rank < ranks; rank++) {
      const x = 84 + rank * span;
      if (row === 0) art += label(x + (span - 5) / 2, 16, rank);
      // Each band is one shard. Its position identifies its owner.
      for (let shard = 0; shard < ranks; shard++) {
        const h = 40 / ranks;
        const stored = stage < cut || rank === shard;
        art += `<rect x="${x}" y="${y + shard * h}" width="${span - 5}" height="${h - 1.2}" rx="1.4" fill="var(--silk)" opacity="${stored ? 1 : 0.1}"/>`;
      }
    }
  });
  const limit = 7 + (306 * 24) / 112;
  art += `<path d="M7 180H313" stroke="var(--border)" stroke-width="8" stroke-linecap="round"/><path d="M7 180h${(306 * total) / 112}" stroke="var(--silk)" stroke-width="8" stroke-linecap="round"/><path d="M${limit} 170v19" stroke="${total <= 24 ? "var(--ok)" : "var(--hot)"}" stroke-width="3"/>`;
  art +=
    label(limit, 210, "24 GB limit", "middle", "var(--silk-muted)") +
    label(317, 210, `${gb(total)} each`, "end", "var(--silk)", 17);
  return diagram(
    "optimizer-shards",
    art,
    `${ranks} ranks, each with ${gb(total)} of persistent state. The limit is 24 GB.`,
    [
      ["Weights", gb(weights)],
      ["Gradients", gb(gradients)],
      ["Adam", gb(adam)],
    ],
    `${total > 24 ? `${gb(total - 24)} over the limit.` : `${gb(24 - total)} free.`} ${["Each rank holds all 16 bytes per parameter.", "Each rank keeps one slice of the Adam state.", "Each rank still holds all the weights.", "Allow space to gather each layer before use."][stage]}`,
    total <= 24,
    print
      ? "Each parameter uses 2 bytes for weights, 2 for gradients and 12 for Adam. Stage 3 splits all three. With eight ranks, this reduces state from 112 GB to 14 GB per rank."
      : "",
  );
}
export const still = () => view(2, 8, true);
