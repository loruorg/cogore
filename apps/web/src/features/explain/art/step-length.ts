import type { Explainer } from "../explain";

/** The product of rate and curvature in each bowl, and the words of the lesson for it. */
const bowls = [
  { rate: 0.6, text: "ηλ &lt; 1" },
  { rate: 1.75, text: "1 &lt; ηλ &lt; 2" },
  { rate: 2.15, text: "ηλ &gt; 2" },
];
const start = -0.72;
const steps = 4;
const from = 0.06;
const each = 0.14;
const time = (step: number) => +((from + each * step) * 100).toFixed(1);

const half = 68;
const deep = 84;
const radius = 12;
const ground = 172;
const centers = [half + 3, 240, 480 - half - 3];
/** The place of the middle of the ball, which rests on the bowl. */
const ball = (x: number) => {
  const slope = (2 * deep * x) / half;
  const long = Math.hypot(1, slope);
  const off = radius + 3;
  return [x * half + ((off * slope) / long) * -1, -deep * x * x - off / long] as const;
};
const length = (points: readonly (readonly [number, number])[]) =>
  points.reduce((sum, [x, y], index) => {
    const [oldX, oldY] = points[index - 1] ?? [x, y];
    return sum + Math.hypot(x - oldX, y - oldY);
  }, 0);
const runs = bowls.map(({ rate, text }, index) => {
  const places = Array.from({ length: steps + 1 }, (_, step) => ball(start * (1 - rate) ** step));
  // The line behind the ball is as long as the way that the ball has made at each step.
  const left = places.map((_, step) => 1 - length(places.slice(0, step + 1)) / length(places));
  return { text, places, left, center: centers[index] };
});
const place = ([x, y]: readonly [number, number]) =>
  `translate(${x.toFixed(1)}px, ${y.toFixed(1)}px)`;
const bowl = Array.from({ length: 17 }, (_, index) => {
  const x = index / 8 - 1;
  return `${index ? "L" : "M"}${(x * half).toFixed(1)} ${(-deep * x * x).toFixed(1)}`;
}).join("");
const frames = (name: string, values: readonly string[]) =>
  `@keyframes step-length-${name} { 0%, ${values.map((value, step) => `${time(step)}%${step === steps ? ", 100%" : ""} { ${value} }`).join(" ")} }`;

/** Four steps down the same bowl with three step sizes: the longest one climbs out. */
export default {
  id: "step-length",
  lesson: "gradient-descent-dynamics",
  section: "Curvature sets the convergence rate",
  after: 2,
  height: 214,
  seconds: 7,
  art: runs
    .map(({ text, places, center }, index) => {
      const path = places
        .map(([x, y], step) => `${step ? "L" : "M"}${x.toFixed(1)} ${y.toFixed(1)}`)
        .join("");
      return (
        `<g transform="translate(${center} ${ground})"><path class="line" d="${bowl}"/>` +
        `<path class="trace way way-${index}" pathLength="1" d="${path}"/>` +
        `<g class="ball-${index}"><circle class="ink" r="${radius}"/>${index === 2 ? `<g class="out"><circle class="hot" r="${radius}"/><path class="line cross" d="M-4.5 -4.5L4.5 4.5M4.5 -4.5L-4.5 4.5"/></g>` : ""}</g>` +
        `<text class="center" y="36">${text}</text></g>`
      );
    })
    .join(""),
  css: `
.explain-step-length {
  .line { stroke-width: 5; }
  text { font-weight: 450; }
  .way { stroke-dasharray: 1 1; }
  .cross { stroke: var(--mask); stroke-width: 4; }
  ${runs.map(({ places }, index) => `.ball-${index} { transform: ${place(places.at(-1) ?? [0, 0])}; }`).join("\n  ")}
}
.explain-step-length[data-live] {
  ${runs.map((_, index) => `.ball-${index} { animation: step-length-ball-${index} var(--loop) cubic-bezier(.3333, 0, .6667, 1) infinite; }\n  .way-${index} { animation: step-length-way-${index} var(--loop) cubic-bezier(.3333, 0, .6667, 1) infinite; }`).join("\n  ")}
  .out { animation: step-length-out var(--loop) linear infinite; }
}
${runs
  .map(({ places, left }, index) =>
    [
      frames(
        `ball-${index}`,
        places.map((spot) => `transform: ${place(spot)};`),
      ),
      frames(
        `way-${index}`,
        left.map((value) => `stroke-dashoffset: ${value.toFixed(4)};`),
      ),
    ].join("\n"),
  )
  .join("\n")}
@keyframes step-length-out { 0%, ${time(3) - 3}% { opacity: 0; } ${time(3)}%, 100% { opacity: 1; } }`,
} satisfies Explainer;
