import type { Explainer } from "../explain";

/** The rule of thumb near a pass rate of 0.5: the interval is 1 / sqrt(n) to each side. */
const few = 100;
const many = 10_000;
const points = (n: number) => 100 / Math.sqrt(n);
/** One item is one square of 2.2 by 2.2, so the side of the square is the root of n. */
const item = 2.2;
const side = (n: number) => Math.sqrt(n) * item;
/** The same length for the interval of 100 items as for the side of 10,000. */
const point = side(many) / (2 * points(few));
const floor = 220;
const from = 0.1;
const to = 0.6;

const ease = (t: number) => (t < 0.5 ? 2 * t * t : 1 - 2 * (1 - t) ** 2);
const samples = Array.from({ length: 21 }, (_, step) => step / 20);
const place = (step: number) => from + (to - from) * step;
const items = (step: number) => {
  const root = Math.sqrt(few) + (Math.sqrt(many) - Math.sqrt(few)) * ease(step);
  return root * root;
};
const keys = (value: (n: number) => number) =>
  samples.map((step) => `${place(step).toFixed(3)}:${value(items(step)).toFixed(3)}`).join(" ");
const frames = (name: string, draw: (n: number) => string) =>
  `@keyframes interval-width-${name} {${[0, ...samples, 1]
    .map((step, index) => {
      const at = index === 0 ? 0 : index > samples.length ? 1 : place(step);
      return `${+(at * 100).toFixed(1)}%{clip-path:${draw(items(step))}}`;
    })
    .join("")}}`;

const middle = floor / 2;
const width = 84;
const gone = (whole: number, seen: number) => `${+(whole - seen).toFixed(1)}px`;
const square = (n: number) =>
  `inset(${gone(floor, side(n))} ${gone(floor, side(n))} 0 0 round 6px)`;
const band = (n: number) => `inset(${gone(middle, points(n) * point)} 0 round 6px)`;

/** The square gets 100 times larger and the interval only 10 times narrower. */
export default {
  id: "interval-width",
  lesson: "variance-and-intervals",
  section: "The error of a mean",
  after: 5,
  height: 258,
  seconds: 7,
  art:
    `<rect class="ink square" width="${floor}" height="${floor}"/>` +
    `<g class="past"><rect class="mid" y="${floor - side(few)}" width="${side(few)}" height="${side(few)}" rx="5"/><text class="num on-ink" x="32" y="214">100</text>` +
    `<rect class="soft" x="372" width="${width}" height="${floor}" rx="6"/><text class="num quiet center" x="414" y="26">±10</text></g>` +
    `<path class="trace" d="M350 ${middle}H478"/>` +
    `<rect class="ink band" x="372" width="${width}" height="${floor}"/>` +
    `<text y="250"><tspan class="num" data-keys="${keys((n) => n)}">10,000</tspan><tspan class="quiet"> items</tspan></text>` +
    `<text class="end" x="480" y="250"><tspan class="num">±</tspan><tspan class="num" data-keys="${keys(points)}">1</tspan><tspan class="quiet"> points</tspan></text>`,
  css: `
.explain-interval-width {
  .square { clip-path: ${square(many)}; }
  .band { clip-path: ${band(many)}; }
}
.explain-interval-width[data-live] {
  .square { animation: interval-width-square var(--loop) linear infinite; }
  .band { animation: interval-width-band var(--loop) linear infinite; }
  .past { animation: interval-width-past var(--loop) linear infinite; }
}
${frames("square", square)}
${frames("band", band)}
@keyframes interval-width-past { 0%, 58% { opacity: 0; } 66%, 100% { opacity: 1; } }`,
} satisfies Explainer;
