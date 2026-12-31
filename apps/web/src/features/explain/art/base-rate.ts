import { ease } from "../ease";
import type { Explainer } from "../explain";

const recall = 0.9;
const falseAlarms = 0.05;
const start = 0.5;
const end = 0.01;
const from = 0.16;
const to = 0.62;
const high = 150;

/** The base rate falls by equal factors, so the end of the fall is as easy to follow as the start. */
const base = (t: number) => start * (end / start) ** ease(t);
const precision = (rate: number) => (recall * rate) / (recall * rate + falseAlarms * (1 - rate));

const moments = Array.from({ length: 17 }, (_, index) => index / 16);
const when = (t: number) => from + (to - from) * t;
const frames = (place: (rate: number) => number) =>
  moments
    .map((t, index) => {
      const at = `${+(when(t) * 100).toFixed(2)}%`;
      const edge = index === 0 ? `0%, ${at}` : index === 16 ? `${at}, 100%` : at;
      return `${edge} { transform: translateX(${(480 * place(base(t))).toFixed(1)}px); }`;
    })
    .join(" ");
const keys = (value: (rate: number) => number) =>
  moments.map((t) => `${when(t).toFixed(4)}:${value(base(t)).toFixed(2)}`).join(" ");

/** The same recall and false positive rate at two base rates: the wall moves, the heights stay. */
export default {
  id: "base-rate",
  lesson: "metrics-and-calibration",
  section: "Four counts and the base rate",
  after: 4,
  height: 268,
  seconds: 7,
  art:
    `<defs><clipPath id="base-rate-all"><rect width="480" height="${high}" rx="8"/></clipPath>` +
    `<clipPath id="base-rate-flagged"><rect y="168" width="480" height="40" rx="8"/></clipPath></defs>` +
    `<g clip-path="url(#base-rate-all)"><rect class="soft" width="480" height="${high}"/>` +
    `<g class="wall"><rect class="ok" x="-480" y="${high * (1 - recall)}" width="480" height="${high * recall}"/>` +
    `<rect class="hot" y="${high * (1 - falseAlarms)}" width="480" height="${high * falseAlarms}"/>` +
    `<rect class="paper" width="4" height="${high}"/></g></g>` +
    `<g clip-path="url(#base-rate-flagged)"><rect class="hot" y="168" width="480" height="40"/>` +
    `<g class="share"><rect class="ok" x="-480" y="168" width="480" height="40"/><rect class="paper" y="168" width="4" height="40"/><path class="glyph" d="M10 183l10 10M20 183l-10 10"/></g></g>` +
    `<path class="glyph" d="M14 188l6 7 12-14"/>` +
    `<text y="260"><tspan class="big num" data-digits="1" data-unit="%" data-keys="${keys((rate) => 100 * precision(rate))}">15.4%</tspan><tspan class="quiet" dx="10">precision</tspan></text>` +
    `<text class="end" x="480" y="260"><tspan class="num" data-keys="${keys((rate) => 100 * rate)}">1</tspan><tspan class="quiet"> positive in </tspan><tspan class="num">100</tspan></text>`,
  css: `
.explain-base-rate {
  .wall { transform: translateX(${480 * end}px); }
  .share { transform: translateX(${(480 * precision(end)).toFixed(1)}px); }
  .glyph { fill: none; stroke: var(--mask); stroke-width: 4; stroke-linecap: round; stroke-linejoin: round; }
}
.explain-base-rate[data-live] {
  .wall { animation: base-rate-wall var(--loop) linear infinite; }
  .share { animation: base-rate-share var(--loop) linear infinite; }
}
@keyframes base-rate-wall { ${frames((rate) => rate)} }
@keyframes base-rate-share { ${frames(precision)} }`,
} satisfies Explainer;
