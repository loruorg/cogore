import type { Explainer } from "../explain";

type Point = readonly [across: number, up: number];
const inputs: readonly Point[] = [
  [0, 0],
  [1, 0],
  [1, 1],
  [0, 1],
];
const relu = (value: number) => Math.max(0, value);
const hidden = ([a, b]: Point): Point => [relu(a + b), relu(a + b - 1)];
const output = ([h1, h2]: Point) => h1 - 2 * h2;

const unit = 214;
const left = 25;
const ground = 239;
const px = ([across, up]: Point): Point => [left + across * unit, ground - up * unit];
const spots = inputs.map((input) => {
  const [x, y] = px(input);
  const [toX, toY] = px(hidden(input));
  return { x, y, toX, toY, on: output(hidden(input)) === 1 };
});

/** The line where the output is one half goes through (0.5, 0) and (1.5, 0.5). */
const [middleX, middleY] = px([1, 0.25]);
const slope = (-Math.atan(0.5) * 180) / Math.PI;
const [squareX, squareY] = px([0.5, 0.5]);
const fold = [0.42, 0.64] as const;
const soft = "cubic-bezier(.3333, 0, .6667, 1)";
const polygon = (points: readonly Point[]) =>
  `polygon(${points.map(([x, y]) => `${x}px ${y}px`).join(", ")})`;

/** No line separates the corners of the square. Two ReLU neurons fold it, and one line does. */
export default {
  id: "xor-fold",
  lesson: "neurons-and-layers",
  section: "Why linear layers collapse",
  after: 5,
  height: 264,
  seconds: 8,
  art:
    `<path class="trace elbow" d="M${px([0, 0]).join(" ")}L${px([1, 0]).join(" ")}L${px([2, 1]).join(" ")}"/>` +
    `<rect class="soft folded" width="480" height="264"/>` +
    `<path class="line cut" d="M-170 0H170"/>` +
    spots
      .map(
        ({ x, y, on }, index) =>
          `<g class="spot-${index}"><circle class="${on ? "ink" : "paper hollow"}" cx="${x}" cy="${y}" r="23"/><text class="num center${on ? " on-ink" : ""}" x="${x}" y="${y + 6}">${on ? 1 : 0}</text></g>`,
      )
      .join(""),
  css: `
.explain-xor-fold {
  .elbow { stroke: var(--soft); stroke-width: 12; }
  .folded { opacity: 0; clip-path: ${polygon(inputs.map(px))}; }
  .hollow { stroke: var(--silk); stroke-width: 4; }
  .cut { stroke-width: 5; transform: translate(${middleX}px, ${middleY}px) rotate(${slope.toFixed(2)}deg); }
  ${spots.map(({ x, y, toX, toY }, index) => `.spot-${index} { transform: translate(${toX - x}px, ${toY - y}px); }`).join("\n  ")}
}
.explain-xor-fold[data-live] {
  .elbow { animation: xor-fold-elbow var(--loop) linear infinite; }
  .folded { opacity: 1; animation: xor-fold-folded var(--loop) ${soft} infinite; }
  .cut { animation: xor-fold-cut var(--loop) ${soft} infinite; }
  ${spots.map((_, index) => `.spot-${index} { animation: xor-fold-${index} var(--loop) ${soft} infinite; }`).join("\n  ")}
}
${spots
  .map(
    ({ x, y, toX, toY }, index) =>
      `@keyframes xor-fold-${index} { 0%, ${fold[0] * 100}% { transform: none; } ${fold[1] * 100}%, 100% { transform: translate(${toX - x}px, ${toY - y}px); } }`,
  )
  .join("\n")}
@keyframes xor-fold-folded { 0%, ${fold[0] * 100}% { clip-path: ${polygon(inputs.map(px))}; } ${fold[1] * 100}%, 100% { clip-path: ${polygon(inputs.map((input) => px(hidden(input))))}; } }
@keyframes xor-fold-elbow { 0%, 58% { opacity: 0; } 64%, 100% { opacity: 1; } }
@keyframes xor-fold-cut {
  0%, 6% { transform: translate(${squareX}px, ${squareY}px) rotate(90deg) scaleX(.72); }
  18%, 22% { transform: translate(${squareX}px, ${squareY}px) rotate(45deg) scaleX(.72); }
  34%, 44% { transform: translate(${squareX}px, ${squareY}px) rotate(0deg) scaleX(.72); }
  70%, 100% { transform: translate(${middleX}px, ${middleY}px) rotate(${slope.toFixed(2)}deg); }
}`,
} satisfies Explainer;
