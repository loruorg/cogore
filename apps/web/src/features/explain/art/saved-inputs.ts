import type { Explainer } from "../explain";

const blocks = 80;
/** One hidden state: 4,096 positions, width 8,192, two bytes for each entry. */
const saved = (4096 * 8192 * 2) / 2 ** 20;
/** A column stands for five blocks, so the picture keeps thick strokes. */
const group = 5;
const up = Array.from({ length: blocks / group }, (_, i) => (i + 1) * group);
const columns = [...up, ...up.slice(0, -1).reverse()];
const peak = up.length - 1;
const gap = 4;
const wide = (480 + gap) / columns.length - gap;
const floor = 208;
const tall = 150;
const from = 5;
const slice = 60 / columns.length;
const when = (column: number) => from + column * slice;
const count = (blocks * saved).toLocaleString("en");
const keys = up
  .map((live, i) => {
    const at = (when(i) + slice) / 100;
    return `${(at - 0.0001).toFixed(4)}:${(live - group) * saved} ${at.toFixed(4)}:${live * saved}`;
  })
  .join(" ");

/** The forward pass saves an input for each block, the backward pass frees them again. */
export default {
  id: "saved-inputs",
  lesson: "memory-budget-of-a-step",
  section: "Size an activation from its shape",
  after: 1,
  height: 240,
  seconds: 7,
  art:
    columns
      .map((live, i) => {
        const x = (i * (wide + gap)).toFixed(2);
        const y = floor - (tall * live) / blocks;
        return (
          `<rect class="soft" x="${x}" y="${floor - wide / 2}" width="${wide.toFixed(2)}" height="${(wide / 2).toFixed(2)}" rx="3"/>` +
          `<rect class="${i === peak ? "ink" : "mid"} c${i}" x="${x}" y="${y}" width="${wide.toFixed(2)}" height="${floor - y}" rx="4"/>`
        );
      })
      .join("") +
    `<text class="big num center" x="240" y="34" data-unit=" MiB" data-keys="${keys}">${count} MiB</text>` +
    `<text class="quiet" y="234">forward</text><text class="center" x="240" y="234"><tspan class="num">${blocks}</tspan> × <tspan class="num">${saved}</tspan> MiB</text><text class="quiet end" x="480" y="234">backward</text>`,
  css: `
.explain-saved-inputs [class*=" c"] { transform-origin: 0 ${floor}px; }
.explain-saved-inputs[data-live] {
  ${columns.map((_, i) => `.c${i} { animation: saved-inputs-${i} var(--loop) var(--ease-out) infinite; }`).join("\n  ")}
}
${columns
  .map(
    (_, i) =>
      `@keyframes saved-inputs-${i} { 0%, ${when(i).toFixed(2)}% { transform: scaleY(0); } ${(when(i) + 2 * slice).toFixed(2)}%, 100% { transform: none; } }`,
  )
  .join("\n")}`,
} satisfies Explainer;
