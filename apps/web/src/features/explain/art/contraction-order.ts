import type { Explainer } from "../explain";

/** The chain is 10 x 1000, 1000 x 10, 10 x 1000. A side of 1000 is 200 units long. */
const long = 200;
/** A side of 10 would be 2 units. It is drawn thicker so that it stays visible. */
const thin = 8;
const right = 480 - long;
/** Both orders write the same number of FLOPs in the same time. */
const slow = 40_000_000;
const fast = 400_000;
const from = 0.06;
const to = 0.7;
/** The two products of the slow order cost the same. */
const half = (from + to) / 2;
const done = from + (to - from) * (fast / slow);
const keys = (value: number, end: number) => `0:0 ${from}:0 ${end.toFixed(4)}:${value} 1:${value}`;
const percent = (at: number) => `${+(at * 100).toFixed(2)}%`;
const last = long - thin;

const rods = (x: number, flat = "", tall = "") =>
  `<rect class="mid ${flat}" x="${x}" y="${last}" width="${long}" height="${thin}" rx="4"/>` +
  `<rect class="mid ${tall}" x="${x + last}" width="${thin}" height="${long}" rx="4"/>`;

/** The long side is summed away and leaves a dot, or the long sides span a wall. */
export default {
  id: "contraction-order",
  lesson: "einsum-and-shapes",
  section: "The order of contractions decides the cost",
  after: 2,
  height: 242,
  seconds: 7,
  art:
    `${rods(0)}<g class="small"><rect class="ink" x="${last}" y="${last}" width="${thin}" height="${thin}"/>` +
    `<text class="num end" x="${last - 12}" y="${last - 14}">10 × 10</text></g>` +
    `<rect class="ink wall" x="${right}" width="${long}" height="${long}"/>${rods(right, "flat", "tall")}` +
    `<text class="num on-ink center large" x="${right + long / 2}" y="105">1000 × 1000</text>` +
    `<text y="236"><tspan class="num" data-keys="${keys(fast, done)}">400,000</tspan><tspan class="quiet"> FLOPs</tspan></text>` +
    `<text class="end" x="480" y="236"><tspan class="num" data-keys="${keys(slow, to)}">40,000,000</tspan><tspan class="quiet"> FLOPs</tspan></text>`,
  css: `
.explain-contraction-order .wall { clip-path: inset(0 round 4px); }
.explain-contraction-order[data-live] {
  .small { animation: contraction-order-small var(--loop) linear infinite; }
  .wall { animation: contraction-order-wall var(--loop) linear infinite; }
  .tall { animation: contraction-order-tall var(--loop) linear infinite; }
  .flat { animation: contraction-order-flat var(--loop) linear infinite; }
  .large { animation: contraction-order-large var(--loop) linear infinite; }
}
@keyframes contraction-order-small { 0%, ${percent(from)} { opacity: 0; } ${percent(from + 0.03)}, 100% { opacity: 1; } }
@keyframes contraction-order-wall {
  0%, ${percent(from)} { clip-path: inset(0 ${long}px 0 0 round 4px); }
  ${percent(half)}, 100% { clip-path: inset(0 0 0 0 round 4px); }
}
@keyframes contraction-order-tall {
  0%, ${percent(from)} { transform: translateX(${-last}px); }
  ${percent(half)}, 100% { transform: none; }
}
@keyframes contraction-order-flat {
  0%, ${percent(half)} { transform: translateY(${-last}px); }
  ${percent(to)}, 100% { transform: none; }
}
@keyframes contraction-order-large { 0%, ${percent(half)} { opacity: 0; } ${percent(half + 0.05)}, 100% { opacity: 1; } }`,
} satisfies Explainer;
