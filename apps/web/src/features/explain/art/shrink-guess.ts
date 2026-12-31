import { ease } from "../ease";
import type { Explainer } from "../explain";

const truth = 2;
const variance = 4;
const best = truth ** 2 / (truth ** 2 + variance);
const from = 0.16;
const to = 0.56;

/** Pixels for one unit of the quantity, and the place of zero. */
const unit = 55;
const zero = 114;
/** Pixels for one unit of squared error. */
const cost = 120;

const moments = Array.from({ length: 13 }, (_, index) => index / 12);
const factor = (t: number) => 1 - (1 - best) * ease(t);
const bias = (c: number) => ((c - 1) * truth) ** 2;
const spread = (c: number) => variance * c * c;
const when = (t: number) => from + (to - from) * t;
const keys = (value: (c: number) => number) =>
  moments.map((t) => `${when(t).toFixed(4)}:${value(factor(t)).toFixed(3)}`).join(" ");
const frames = (move: (c: number) => number) =>
  moments
    .map((t, index) => {
      const at = `${+(when(t) * 100).toFixed(2)}%`;
      const edge = index === 0 ? `0%, ${at}` : index === 12 ? `${at}, 100%` : at;
      return `${edge} { transform: translateX(${(cost * move(factor(t))).toFixed(1)}px); }`;
    })
    .join(" ");

/** Fifteen estimates: evenly spaced quantiles of a normal, set to the exact mean and variance. */
const quantiles = [
  -1.83, -1.28, -0.97, -0.73, -0.52, -0.34, -0.17, 0, 0.17, 0.34, 0.52, 0.73, 0.97, 1.28, 1.83,
];
const scale = Math.sqrt(quantiles.length / quantiles.reduce((sum, z) => sum + z * z, 0));
const heights = [3, 1, 4, 2, 0, 3, 1, 4, 2, 0, 3, 1, 4, 2, 0];
const dots = quantiles
  .map((z, index) => {
    const value = truth + z * scale * Math.sqrt(variance);
    return `<circle class="ink guess" style="--x:${(value * unit).toFixed(1)}px" cy="${42 + (heights[index] ?? 0) * 26}" r="9"/>`;
  })
  .join("");

/** Every estimate moves half the way to zero: the scatter shrinks more than the center moves. */
export default {
  id: "shrink-guess",
  lesson: "bias-variance-regularization",
  section: "How shrinkage reduces variance at the cost of bias",
  after: 3,
  height: 280,
  seconds: 7,
  art:
    `<defs><clipPath id="shrink-guess-off"><path d="M0 0H${zero + truth * unit}V200H0Z"/></clipPath>` +
    `<clipPath id="shrink-guess-bar"><rect y="182" width="480" height="40" rx="8"/></clipPath></defs>` +
    `<text class="center num quiet" x="${zero}" y="14">0</text><text class="center num" x="${zero + truth * unit}" y="14">2</text>` +
    `<g clip-path="url(#shrink-guess-off)"><g class="off"><rect class="mid" x="${zero + truth * unit}" y="26" width="200" height="136"/></g></g>` +
    `<path class="trace" d="M${zero} 26V162"/><path class="line" d="M${zero + truth * unit} 26V162"/>` +
    `<g transform="translate(${zero})">${dots}</g>` +
    `<g clip-path="url(#shrink-guess-bar)"><g class="total"><rect class="mid" x="-480" y="182" width="480" height="40" rx="8"/></g>` +
    `<g class="spread"><rect class="ink" x="-480" y="182" width="480" height="40"/><rect class="paper" y="182" width="4" height="40"/></g></g>` +
    `<text class="on-ink" x="14" y="207">variance</text>` +
    `<text class="off-label" x="${cost * (bias(best) + spread(best)) + 14}" y="207">bias²</text>` +
    `<text y="272"><tspan class="big num" data-digits="1" data-keys="${keys((c) => bias(c) + spread(c))}">2.0</tspan><tspan class="quiet" dx="10">squared error</tspan></text>` +
    `<text class="end" x="480" y="272"><tspan class="quiet">c = </tspan><tspan class="num" data-digits="2" data-keys="${keys((c) => c)}">0.50</tspan></text>`,
  css: `
.explain-shrink-guess {
  .guess { stroke: var(--mask); stroke-width: 3; paint-order: stroke; transform: translateX(calc(var(--x) * ${best})); }
  .off { transform: translateX(${(best - 1) * truth * unit}px); }
  .total { transform: translateX(${cost * (bias(best) + spread(best))}px); }
  .spread { transform: translateX(${cost * spread(best)}px); }
}
.explain-shrink-guess[data-live] {
  .guess { animation: shrink-guess-dots var(--loop) cubic-bezier(.3333, 0, .6667, 1) infinite; }
  .off { animation: shrink-guess-off var(--loop) cubic-bezier(.3333, 0, .6667, 1) infinite; }
  .off-label { animation: shrink-guess-label var(--loop) linear infinite; }
  .total { animation: shrink-guess-total var(--loop) linear infinite; }
  .spread { animation: shrink-guess-spread var(--loop) linear infinite; }
}
@keyframes shrink-guess-dots {
  0%, ${from * 100}% { transform: translateX(var(--x)); }
  ${to * 100}%, 100% { transform: translateX(calc(var(--x) * ${best})); }
}
@keyframes shrink-guess-off { 0%, ${from * 100}% { transform: none; } ${to * 100}%, 100% { transform: translateX(${(best - 1) * truth * unit}px); } }
@keyframes shrink-guess-label { 0%, 50% { opacity: 0; } 56%, 100% { opacity: 1; } }
@keyframes shrink-guess-total { ${frames((c) => bias(c) + spread(c))} }
@keyframes shrink-guess-spread { ${frames(spread)} }`,
} satisfies Explainer;
