import { diagram, label } from "../kit/diagram";
import { layout } from "./model";
export function view(tp: number, pp: number, print = false) {
  const { dp, gb, seconds } = layout(tp, pp);
  let art =
    label(0, 15, "Node", "start", "var(--silk-muted)") +
    label(56, 15, "Solid GPUs form one replica", "start");
  for (let node = 0; node < 8; node++) {
    const y = 27 + node * 24;
    art += label(19, y + 14, node + 1, "middle", "var(--silk-muted)");
    for (let col = 0; col < 8; col++) {
      const i = node * 8 + col;
      const x = 54 + col * 32;
      const bright = i < tp * pp;
      const ink = bright ? "var(--silk)" : "var(--copper)";
      const start = i % tp === 0;
      const end = (i + 1) % tp === 0;
      const len = Math.min(8, tp) * 32 - 5;
      if (start || col === 0)
        art += `<rect x="${x}" y="${y}" width="${len}" height="19" rx="6" fill="${ink}" opacity="${bright ? 0.28 : 0.13}"/>`;
      if (!end && col !== 7)
        art += `<path d="M${x + 18} ${y + 9}h24" stroke="${ink}" stroke-width="2"/>`;
      art += `<rect x="${x + 3}" y="${y + 2}" width="21" height="15" rx="3" fill="${bright ? ink : "var(--mask-raised)"}" stroke="${ink}"/><path d="M${x + 9} ${y + 6}v7m4 -7v7m4 -7v7" stroke="${bright ? "var(--mask)" : "var(--copper)"}" stroke-width="1.5"/>`;
    }
    if (tp > 8 && node % 2 === 0)
      art += `<path d="M303 ${y + 9}h5q8 0 8 8v8q0 8 -8 8h-5" fill="none" stroke="var(--hot)" stroke-width="2"/>`;
  }
  const fits = gb <= 80;
  return diagram(
    "layout-planner",
    art,
    `${dp} replicas. Each has ${pp} stages of ${tp} GPUs. One row is a node.`,
    [
      ["Replicas", String(dp)],
      ["Per GPU", `${gb} GB`],
      ["Step estimate", fits ? `${seconds.toFixed(2)} s` : "No fit"],
    ],
    !fits
      ? "State and scratch exceed 80 GB. Split the model across more GPUs."
      : tp > 8
        ? "The group crosses nodes. Link speed drops from 400 to 50 GB/s."
        : `Each group fits on one node. Each GPU runs at 400 TFLOP/s for a 131,072-token step.`,
    fits && seconds <= 4,
    print
      ? "Each replica uses 16 bytes per parameter plus 8 GB per GPU. For 131,072 tokens at 400 TFLOP/s per GPU, two local groups of eight take about 3 s. One group of 16 crosses nodes and takes almost 9 s."
      : "",
  );
}
export const still = () => view(8, 2, true);
