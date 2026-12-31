import { ease } from "../ease";
import type { Explainer } from "../explain";

const points = [1, 2, 4, 9, 10, 12];
const mean = (values: readonly number[]) =>
  values.reduce((sum, value) => sum + value, 0) / values.length;
type Pair = readonly [left: number, right: number];
/** The number of points on the left side: sorted points never change sides out of order. */
const assign = ([left, right]: Pair) =>
  points.filter((point) => (point - left) ** 2 <= (point - right) ** 2).length;
const move = (side: number): Pair => [mean(points.slice(0, side)), mean(points.slice(side))];
const cost = ([left, right]: Pair, side: number) =>
  points.reduce((sum, point, index) => sum + (point - (index < side ? left : right)) ** 2, 0);

const starts: Pair = [1, 2];
const sideA = assign(starts);
const second = move(sideA);
const sideB = assign(second);
const third = move(sideB);

const first = [0.1, 0.28] as const;
const swap = [0.36, 0.48] as const;
const last = [0.56, 0.7] as const;

const unit = 39;
const top = 30;
const ground = 160;
const x = (value: number) => +(25 + (value - 1) * unit).toFixed(1);
const px = (value: number) => +(value * unit).toFixed(1);
const soft = "cubic-bezier(.3333, 0, .6667, 1)";
const moments = Array.from({ length: 9 }, (_, index) => index / 8);
const keys = ([from, to]: readonly [number, number], a: Pair, b: Pair, side: number) =>
  moments
    .map((t) => {
      const e = ease(t);
      const now: Pair = [a[0] + (b[0] - a[0]) * e, a[1] + (b[1] - a[1]) * e];
      return `${(from + (to - from) * t).toFixed(4)}:${cost(now, side).toFixed(2)}`;
    })
    .join(" ");

/** A spoke is longer than the picture is high. It turns on its point, and a clip ends it at the centers. */
const turn = (point: number, center: number) =>
  `rotate(${((Math.atan(px(center - point) / (ground - top)) * 180) / Math.PI).toFixed(1)}deg)`;
const fine = [0, 0.2, 0.35, 0.5, 0.65, 0.8, 1];
const swing = ([from, to]: readonly [number, number], point: number, a: number, b: number) =>
  fine
    .map(
      (t) =>
        `${((from + (to - from) * t) * 100).toFixed(1)}% { transform: ${turn(point, a + (b - a) * ease(t))}; }`,
    )
    .join(" ");
const spokes = points.map((point, index) => {
  const center = (pair: Pair, side: number) => pair[index < side ? 0 : 1];
  const stops = [
    center(starts, sideA),
    center(second, sideA),
    center(second, sideB),
    center(third, sideB),
  ] as const;
  const path = `d="M0 0V-400"`;
  return {
    art: `<g transform="translate(${x(point)} ${ground})"><g class="spoke-${index}"><path class="${index < sideB ? "line" : "trace"}" ${path}/>${index < sideB && index >= sideA ? `<path class="trace other" ${path}/>` : ""}</g></g>`,
    still: `.spoke-${index} { transform: ${turn(point, stops[3])}; }`,
    live: `.spoke-${index} { animation: two-centers-${index} var(--loop) linear infinite; }`,
    frames: `@keyframes two-centers-${index} { 0% { transform: ${turn(point, stops[0])}; } ${swing(first, point, stops[0], stops[1])} ${stops[1] === stops[2] ? "" : swing(swap, point, stops[1], stops[2])} ${swing(last, point, stops[2], stops[3])} 100% { transform: ${turn(point, stops[3])}; } }`,
  };
});
const steps = (name: string, a: string, b: string, c: string) =>
  `@keyframes two-centers-${name} { 0%, ${first[0] * 100}% { ${a}; } ${first[1] * 100}%, ${last[0] * 100}% { ${b}; } ${last[1] * 100}%, 100% { ${c}; } }`;
const diamond = "M0 -17L17 0L0 17L-17 0Z";
const shift = (from: number, to: number) => `transform: translateX(${px(to - from)}px)`;

/** Two centers jump to the mean of their points, and the points between them change sides. */
export default {
  id: "two-centers",
  lesson: "embeddings-clusters-pca",
  section: "K-means",
  after: 1,
  height: 262,
  seconds: 8,
  art:
    `<defs><clipPath id="two-centers-between"><path d="M-20 ${top}H500V${ground}H-20Z"/></clipPath></defs>` +
    `<g clip-path="url(#two-centers-between)">${spokes.map(({ art }) => art).join("")}</g>` +
    points
      .map((point, index) => {
        const circle = (tone: string) =>
          `<circle class="${tone} point" cx="${x(point)}" cy="${ground}" r="13"/>`;
        return (
          circle(index < sideB ? "ink" : "mid") +
          (index < sideB && index >= sideA ? circle("mid other") : "") +
          `<text class="center num" x="${x(point)}" y="198">${point}</text>`
        );
      })
      .join("") +
    `<g transform="translate(${x(starts[1])} ${top})"><path class="mid center-b" d="${diamond}"/></g>` +
    `<g transform="translate(${x(starts[0])} ${top})"><path class="ink center-a" d="${diamond}"/></g>` +
    `<text y="254"><tspan class="big num" data-digits="2" data-keys="0:${cost(starts, sideA)} ${keys(first, starts, second, sideA)} ${swap[0]}:${cost(second, sideA).toFixed(2)} ${swap[1]}:${cost(second, sideB).toFixed(2)} ${keys(last, second, third, sideB)}">9.33</tspan><tspan class="quiet" dx="10">squared distances</tspan></text>`,
  css: `
.explain-two-centers {
  [class*="center-"] { stroke: var(--mask); stroke-width: 4; stroke-linejoin: round; paint-order: stroke; }
  .point { stroke: var(--mask); stroke-width: 4; paint-order: stroke; }
  .other { opacity: 0; }
  .center-a { ${shift(starts[0], third[0])}; }
  .center-b { ${shift(starts[1], third[1])}; }
  ${spokes.map(({ still }) => still).join("\n  ")}
}
.explain-two-centers[data-live] {
  .center-a { animation: two-centers-left var(--loop) ${soft} infinite; }
  .center-b { animation: two-centers-right var(--loop) ${soft} infinite; }
  .other { animation: two-centers-other var(--loop) linear infinite; }
  ${spokes.map(({ live }) => live).join("\n  ")}
}
${spokes.map(({ frames }) => frames).join("\n")}
${steps("left", "transform: none", shift(starts[0], second[0]), shift(starts[0], third[0]))}
${steps("right", "transform: none", shift(starts[1], second[1]), shift(starts[1], third[1]))}
@keyframes two-centers-other { 0%, 39% { opacity: 1; } 45%, 100% { opacity: 0; } }`,
} satisfies Explainer;
