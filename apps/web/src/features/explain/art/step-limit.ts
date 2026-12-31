import type { Explainer } from "../explain";

/** Each step multiplies the error by 1 - rate * curvature: here -0.8 and -1.25. */
const steps = 8;
const wide = 98;
const deep = 160;
const from = 0.05;
const to = 0.68;

const run = (start: number, factor: number) =>
  Array.from({ length: steps + 1 }, (_, step) => {
    const error = start * factor ** step;
    return [+(error * wide).toFixed(1), +(-error * error * deep).toFixed(1)] as const;
  });
const walks = [
  {
    name: "in",
    center: 110,
    points: run(1, -0.8),
    label: "η &lt; 2/λ",
    glyph: "ok",
    sign: "M-46 39l5 5l9 -10",
  },
  {
    name: "out",
    center: 370,
    points: run(0.8 ** steps, -1.25),
    label: "η &gt; 2/λ",
    glyph: "hot",
    sign: "M-46 34l10 10m0 -10l-10 10",
  },
];

const bowl = Array.from({ length: 25 }, (_, step) => {
  const x = -1.06 + (2.12 * step) / 24;
  return `${(x * wide).toFixed(1)} ${(-x * x * deep).toFixed(1)}`;
}).join("L");
const place = (step: number) => `${+((from + ((to - from) * step) / steps) * 100).toFixed(2)}%`;

const drawn = walks.map(({ name, center, points, label, glyph, sign }) => {
  const lengths = points.map(([x, y], step) => {
    const before = points[step - 1];
    return before ? Math.hypot(x - before[0], y - before[1]) : 0;
  });
  const whole = lengths.reduce((sum, length) => sum + length, 0);
  const left = (step: number) =>
    +(whole - lengths.slice(0, step + 1).reduce((sum, length) => sum + length, 0)).toFixed(1);
  const end = points[steps] ?? [0, 0];
  return {
    art:
      `<g transform="translate(${center} 188)"><path class="trace bowl" d="M${bowl}"/>` +
      `<path class="line ${name}-way" stroke-dasharray="${whole.toFixed(1)} ${(whole + 9).toFixed(1)}" d="M${points.map((point) => point.join(" ")).join("L")}"/>` +
      `<circle class="ink ${name}" r="11"/><text class="center label" x="10" y="44">${label}</text><path class="line ${glyph} sign" d="${sign}"/></g>`,
    still: `  .${name} { transform: translate(${end[0]}px, ${end[1]}px); }`,
    css: `@keyframes step-limit-${name} {0%{transform:translate(${points[0]?.[0]}px,${points[0]?.[1]}px)}${points
      .map(([x, y], step) => `${place(step)}{transform:translate(${x}px,${y}px)}`)
      .join("")}100%{transform:translate(${end[0]}px,${end[1]}px)}}
@keyframes step-limit-${name}-way {0%{stroke-dashoffset:${whole.toFixed(1)}}${points
      .map((_, step) => `${place(step)}{stroke-dashoffset:${left(step)}}`)
      .join("")}100%{stroke-dashoffset:0}}`,
  };
});

/** Two valleys with the same curvature. A step over the limit climbs out. */
export default {
  id: "step-limit",
  lesson: "gradients-and-jacobians",
  section: "Curvature limits the step",
  after: 3,
  height: 236,
  seconds: 7,
  art: drawn.map(({ art }) => art).join(""),
  css: `
.explain-step-limit {
  .bowl { stroke-width: 8; }
  .label { font-weight: 450; }
${drawn.map(({ still }) => still).join("\n")}
}
.explain-step-limit[data-live] {
${walks
  .flatMap(({ name }) => [name, `${name}-way`])
  .map(
    (name) =>
      `  .${name} { animation: step-limit-${name} var(--loop) var(--ease-in-out) infinite; }`,
  )
  .join("\n")}
  .sign { animation: step-limit-sign var(--loop) linear infinite; }
}
@keyframes step-limit-sign { 0%, ${to * 100}% { opacity: 0; } ${to * 100 + 5}%, 100% { opacity: 1; } }
${drawn.map(({ css }) => css).join("\n")}`,
} satisfies Explainer;
