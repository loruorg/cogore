import type { Explainer } from "../explain";

const limit = 1.96;
const looks = 20;
/** The new evidence of each look in one test with no effect. */
const batches = [
  0.1, 0.8, 0.4, 0, 1.7, 2.8, -1.3, -1.2, -2.7, -2.6, -0.6, 0.2, 1.1, 0.5, -0.6, -0.6, 0.6, 0.7,
  -0.8, 0.7,
];
let total = 0;
const scores = batches.map((batch, index) => {
  total += batch;
  return total / Math.sqrt(index + 1);
});
const alarm = scores.findIndex((score) => Math.abs(score) > limit);

/** The share of tests with no effect that pass the limit at one of the first looks, by integration. */
const falseAlarms = (() => {
  const cells = 80;
  const normal = (value: number) => Math.exp(-value * value * 0.5) / Math.sqrt(2 * Math.PI);
  const rates: number[] = [];
  let inside: { at: number; mass: number }[] = [{ at: 0, mass: 1 }];
  for (let look = 1; look <= looks; look++) {
    const edge = limit * Math.sqrt(look);
    const wide = (2 * edge) / cells;
    const before = inside;
    inside = Array.from({ length: cells }, (_, cell) => {
      const at = -edge + (cell + 0.5) * wide;
      return {
        at,
        mass: before.reduce((sum, from) => sum + from.mass * normal(at - from.at), 0) * wide,
      };
    });
    rates.push(1 - inside.reduce((sum, { mass }) => sum + mass, 0));
  }
  return rates;
})();

const from = 0.1;
const to = 0.66;
const step = 23.4;
const x = (index: number) => +(16 + index * step).toFixed(1);
const y = (score: number) => +(112 - score * 36).toFixed(1);
const when = (index: number) => from + ((to - from) * index) / (looks - 1);
const stairs = (value: (index: number) => number) =>
  scores
    .map((_, index) =>
      index === 0
        ? `0:${value(0).toFixed(2)}`
        : `${when(index).toFixed(4)}:${value(index - 1).toFixed(2)} ${when(index).toFixed(4)}:${value(index).toFixed(2)}`,
    )
    .join(" ");
const line = scores.map((score, index) => `${index ? "L" : "M"}${x(index)} ${y(score)}`).join("");
const [upper, lower] = [y(limit), y(-limit)];
const mark = (index: number, name: string, glyph: string) =>
  `<g transform="translate(${x(index)} ${y(scores[index] ?? 0)})"><g class="${name}"><circle class="${name === "alarm" ? "hot" : "ok"}" r="14"/><path class="line glyph" d="${glyph}"/></g></g>`;

const pop = (name: string, index: number) => {
  const start = when(index) * 100;
  return `@keyframes peeking-${name} { 0%, ${start.toFixed(2)}% { transform: scale(0); animation-timing-function: cubic-bezier(.16, 1, .3, 1); } ${(start + 6).toFixed(2)}%, 100% { transform: none; } }`;
};

/** One test with no effect: its score leaves the limits at one look and ends inside them. */
export default {
  id: "peeking",
  lesson: "online-experiments",
  section: "Peeking",
  after: 2,
  height: 280,
  seconds: 7.5,
  art:
    `<defs><clipPath id="peeking-past"><rect class="past" x="-10" width="${x(looks - 1) + 18}" height="230"/></clipPath></defs>` +
    `<rect class="soft" width="480" height="${upper}" rx="8"/><rect class="soft" y="${lower}" width="480" height="${upper}" rx="8"/>` +
    `<text class="quiet" x="16" y="${(upper / 2 + 6).toFixed(1)}">p &lt; 0.05</text>` +
    `<g clip-path="url(#peeking-past)"><path class="line walk" d="${line}"/>` +
    scores
      .map((score, index) => `<circle class="ink" cx="${x(index)}" cy="${y(score)}" r="6"/>`)
      .join("") +
    `</g>${mark(alarm, "alarm", "M-5 -5L5 5M5 -5L-5 5")}${mark(looks - 1, "calm", "M-6 0.5L-2 5L6 -4.5")}` +
    `<text y="272"><tspan class="big num" data-unit="%" data-keys="${stairs((index) => 100 * (falseAlarms[index] ?? 0))}">25%</tspan><tspan class="quiet" dx="10">false alarms</tspan></text>` +
    `<text class="end" x="480" y="272"><tspan class="quiet">looks </tspan><tspan class="num" data-keys="${stairs((index) => index + 1)}">20</tspan></text>`,
  css: `
.explain-peeking {
  .walk { stroke-width: 4; }
  .line.glyph { stroke: var(--mask); stroke-width: 4; }
}
.explain-peeking[data-live] {
  .past { animation: peeking-past var(--loop) linear infinite; }
  .alarm { animation: peeking-alarm var(--loop) linear infinite; }
  .calm { animation: peeking-calm var(--loop) linear infinite; }
}
@keyframes peeking-past { 0%, ${from * 100}% { transform: translateX(${-19 * step}px); } ${to * 100}%, 100% { transform: none; } }
${pop("alarm", alarm)}
${pop("calm", looks - 1)}`,
} satisfies Explainer;
