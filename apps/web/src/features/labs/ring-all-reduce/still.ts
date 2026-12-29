import { diagram, label } from "../kit/diagram";
import { duration } from "../kit/format";
import { chunk, costs } from "./model";
export const ranks = [
  { x: 160, y: 29 },
  { x: 272, y: 98 },
  { x: 160, y: 167 },
  { x: 48, y: 98 },
];
export const size = (power: number) =>
  power < 10 ? `${2 ** power} KiB` : `${2 ** (power - 10)} MiB`;
export function view(step: number, power: number, print = false) {
  const { rank, total, full, from, reduce } = chunk(step);
  const { ring, tree } = costs(1024 * 2 ** power);
  let art =
    '<path d="M160 33 272 102 160 171 48 102Z" fill="none" stroke="var(--border-strong)" stroke-width="12"/>';
  ranks.forEach(({ x, y }, i) => {
    const next = ranks[(i + 1) % 4];
    if (!next) return;
    const angle = (Math.atan2(next.y - y, next.x - x) * 180) / Math.PI;
    art += `<g transform="translate(${x} ${y}) rotate(${angle})" fill="${i === from && step ? "var(--silk)" : "var(--copper)"}"><path d="M20 -1H110V1H20Z M60 -6 72 0 60 6Z"/></g>`;
  });
  ranks.forEach(({ x, y }, i) => {
    const active = i === rank || full.includes(i);
    const ink = active ? "var(--mask)" : "var(--silk)";
    art += `<g transform="translate(${x} ${y})"><path d="M-43 15 0 39 43 15 0 -9Z" fill="var(--border)"/>
 <path d="M-42 0V11L0 35 42 11V0Z" fill="var(--copper)"/><path d="M0 24V35L42 11V0Z" fill="var(--mask)" opacity=".55"/>
 <path d="M-42 0 0 -24 42 0 0 24Z" fill="${active ? "var(--silk)" : "var(--mask-raised)"}" stroke="var(--silk)" stroke-linejoin="round"/>
 ${label(0, 5, `R${i}`, "middle", ink, 16)}
 ${[0, 1, 2, 3].map((n) => `<path d="M${-35 + 8 * n} ${7 + 4.55 * n}l5 2.85" stroke="var(--mask)" stroke-width="3"/>`).join("")}</g>`;
  });
  const a = ranks[from],
    b = ranks[rank];
  if (step && a && b)
    art += `<g data-packet transform="translate(${(a.x + b.x) / 2} ${(a.y + b.y) / 2})"><path d="M0 -7 10 0 0 7 -10 0Z" stroke="var(--mask)" stroke-width="2"/></g>`;
  art +=
    label(160, 92, `A = ${total}`, "middle", "var(--silk)", 22) +
    label(160, 114, reduce ? "Reduce" : "Gather", "middle", "var(--silk-muted)");
  const detail =
    step === 0
      ? "R0 starts with 1."
      : reduce
        ? `R${rank} adds ${rank + 1} to ${total - rank - 1}.`
        : `${full.length} ranks have the sum.`;
  return diagram(
    "ring-all-reduce",
    art,
    `Step ${step}. Chunk A is at rank ${rank}. ${detail}`,
    [
      ["Buffer", size(power)],
      ["Ring", duration(ring).replace(" us", " µs")],
      ["Tree", duration(tree).replace(" us", " µs")],
    ],
    `${detail} ${ring < tree ? "Six small transfers win." : "Four tree rounds win."} Each link takes 3 µs plus transfer at 50 GB/s.`,
    ring < tree,
    print
      ? "The four ranks contribute 1, 2, 3 and 4. After three rounds, R3 has their sum. Three more rounds copy it to all ranks. The ring sends 1.5 buffers per rank. The tree moves a full buffer at each level."
      : "",
  );
}
export const still = () => view(3, 6, true);
