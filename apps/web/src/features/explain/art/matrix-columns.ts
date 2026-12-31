import { heavy } from "../ease";
import type { Explainer } from "../explain";

/** W has the columns (2, 0) and (1, 3). The vector x is (1, 2). */
const first = [2, 0] as const;
const second = [1, 3] as const;
const vector = [1, 2] as const;
const unit = 40;
const moves = [
  { from: 0.08, to: 0.3 },
  { from: 0.38, to: 0.64 },
] as const;

/** The matrix at a moment: the first column moves, then the second one. */
const matrix = (at: number) => {
  const [a, b] = moves.map(({ from, to }) =>
    heavy(Math.min(1, Math.max(0, (at - from) / (to - from)))),
  ) as [number, number];
  return {
    a: 1 + (first[0] - 1) * a,
    c: first[1] * a,
    b: second[0] * b,
    d: 1 + (second[1] - 1) * b,
  };
};
type Matrix = ReturnType<typeof matrix>;
const samples = moves.flatMap(({ from, to }) =>
  Array.from({ length: 15 }, (_, step) => from + ((to - from) * step) / 14),
);
const frames = (name: string, draw: (now: Matrix) => string) =>
  `@keyframes matrix-columns-${name} {${[0, ...samples, 1]
    .map((at) => `${+(at * 100).toFixed(2)}%{transform:${draw(matrix(at))}}`)
    .join("")}}`;
const keys = (value: (now: Matrix) => number) =>
  samples.map((at) => `${at.toFixed(4)}:${value(matrix(at)).toFixed(2)}`).join(" ");

const n = (value: number) => +value.toFixed(3);
const map = ({ a, b, c, d }: Matrix) => `matrix(${n(a)},${n(c)},${n(b)},${n(d)},0,0)`;
const put = (x: number, y: number) => (now: Matrix) =>
  `translate(${n((now.a * x + now.b * y) * unit)}px,${n((now.c * x + now.d * y) * unit)}px)`;
const note = (now: Matrix) =>
  `translate(${n((now.a * vector[0] + now.b * vector[1]) * unit)}px,${n(-(now.c * vector[0] + now.d * vector[1]) * unit)}px)`;
const places = {
  map,
  one: put(1, 0),
  two: put(0, 1),
  sum: put(...vector),
  note,
};
const end = matrix(1);

const cells = { wide: 3, high: 2 };
const grid = [
  ...Array.from({ length: cells.wide + 1 }, (_, x) => `M${x * unit} 0V${cells.high * unit}`),
  ...Array.from({ length: cells.high + 1 }, (_, y) => `M0 ${y * unit}H${cells.wide * unit}`),
].join("");
const entry = (x: number, y: number, value: number, of: (now: Matrix) => number) =>
  `<text class="big num center" x="${x}" y="${y}" data-keys="${keys(of)}">${value}</text>`;

const coordinate = (value: number, of: (now: Matrix) => number) =>
  `<tspan data-keys="${keys(of)}">${value}</tspan>`;

/** The columns of a matrix are the places where the two unit vectors land. */
export default {
  id: "matrix-columns",
  lesson: "matrices-as-maps",
  section: "A matrix moves vectors",
  after: 4,
  height: 292,
  seconds: 7,
  art:
    `<g transform="translate(11 281) scale(1 -1)">` +
    `<g class="map"><path class="rule" d="${grid}"/><path class="soft" d="M0 0H${unit}V${unit}H0Z"/>` +
    `<path class="trace" d="M0 0H${unit}V${2 * unit}"/></g>` +
    `<g class="map"><path class="line" d="M${unit} 0H0V${unit}"/></g>` +
    `<circle class="ink one" r="7"/><circle class="ink two" r="7"/><circle class="ink sum" r="11"/></g>` +
    `<g transform="translate(11 281)"><g class="note"><text class="num center" y="-20">(${coordinate(4, (now) => now.a + 2 * now.b)}, ${coordinate(6, (now) => now.c + 2 * now.d)})</text></g></g>` +
    entry(397, 60, 2, (now) => now.a) +
    entry(447, 60, 1, (now) => now.b) +
    entry(397, 110, 0, (now) => now.c) +
    entry(447, 110, 3, (now) => now.d) +
    `<path class="line" d="M374 22H366V122H374M470 22H478V122H470"/>`,
  css: `
.explain-matrix-columns {
  .map path { vector-effect: non-scaling-stroke; }
  .map .line { stroke-width: 7; }
${Object.entries(places)
  .map(([name, draw]) => `  .${name} { transform: ${draw(end)}; }`)
  .join("\n")}
}
.explain-matrix-columns[data-live] {
${Object.keys(places)
  .map((name) => `  .${name} { animation: matrix-columns-${name} var(--loop) linear infinite; }`)
  .join("\n")}
}
${Object.entries(places)
  .map(([name, draw]) => frames(name, draw))
  .join("\n")}`,
} satisfies Explainer;
