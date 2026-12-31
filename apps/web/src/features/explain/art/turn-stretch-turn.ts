import type { Explainer } from "../explain";

/** The matrix (3 0; 4 5). Its transpose times itself is (25 20; 20 25), so v lies at 45 degrees. */
const sigma = [Math.sqrt(45), Math.sqrt(5)] as const;
const into = [45, 135] as const;
/** The first output direction is (1, 3) and the second is (-3, 1). */
const out = (Math.atan2(3, 1) * 180) / Math.PI;
const unit = 17.5;

const phases = { turn: [0.06, 0.22], stretch: [0.27, 0.49], back: [0.54, 0.72] } as const;
const percent = (at: number) => `${+(at * 100).toFixed(1)}%`;

/** The three states of one axis: its angle and its length. */
const axis = (index: 0 | 1) => {
  const level = index * 90;
  return [
    { angle: into[index], length: 1 },
    { angle: level, length: 1 },
    { angle: level, length: sigma[index] },
    { angle: out + level, length: sigma[index] },
  ];
};
type State = ReturnType<typeof axis>[number];
const deg = (angle: number) => `rotate(${+(-angle).toFixed(2)}deg)`;
const far = (length: number) => `translateX(${+length.toFixed(1)}px)`;
const parts = [0, 1] as const;
const movers = parts.flatMap((index) => {
  const states = axis(index);
  // A label beside its tip needs more room than one above it.
  const side = (angle: number) => Math.cos((angle * Math.PI) / 180) * 14;
  return [
    {
      name: `line-${index}`,
      states: states.map(({ angle, length }) => `${deg(angle)} scaleX(${length.toFixed(3)})`),
    },
    {
      name: `tip-${index}`,
      states: states.map(({ angle, length }) => `${deg(angle)} ${far(length * unit)}`),
    },
    {
      name: `note-${index}`,
      states: states.map(
        ({ angle, length }: State) =>
          `${deg(angle)} ${far(length * unit + 24)} ${deg(-angle)} ${far(side(angle))}`,
      ),
    },
  ];
});
const shape = {
  name: "shape",
  states: [
    "rotate(0deg) scale(1)",
    "rotate(0deg) scale(1)",
    `rotate(0deg) scale(${sigma[0].toFixed(3)},${sigma[1].toFixed(3)})`,
    `${deg(out)} scale(${sigma[0].toFixed(3)},${sigma[1].toFixed(3)})`,
  ],
};
const all = [shape, ...movers];

/** Points of the curve of --ease-in-out, so a number counts with the shape. */
const curve = Array.from({ length: 13 }, (_, step) => {
  const u = step / 12;
  const v = 1 - u;
  return [3 * v * v * u * 0.65 + 3 * v * u * u * 0.35 + u ** 3, 3 * v * u * u + u ** 3] as const;
});
const keys = (end: number) => {
  const [start, stop] = phases.stretch;
  return curve
    .map(([x, y]) => `${(start + (stop - start) * x).toFixed(4)}:${(1 + (end - 1) * y).toFixed(3)}`)
    .join(" ");
};

const words = [
  { word: "turn", phase: phases.turn, y: 112 },
  { word: "stretch", phase: phases.stretch, y: 146 },
  { word: "turn", phase: phases.back, y: 180 },
];

/** The unit circle turns, stretches along two axes and turns again. */
export default {
  id: "turn-stretch-turn",
  lesson: "low-rank-and-svd",
  section: "Change axes, scale and change axes again",
  height: 264,
  seconds: 8,
  art:
    `<g transform="translate(184 142)"><circle class="soft shape" r="${unit}"/><circle class="rule" r="${unit}"/>` +
    parts
      .map(
        (index) =>
          `<path class="line line-${index}" d="M0 0H${unit}"/><circle class="ink tip-${index}" r="8"/>` +
          `<g class="note-${index}"><text class="num center" y="6" data-digits="2" data-keys="${keys(sigma[index])}">${sigma[index].toFixed(2)}</text></g>`,
      )
      .join("") +
    `</g>` +
    words
      .map(
        ({ word, y }, index) =>
          `<text class="quiet end past-${index}" x="480" y="${y}">${word}</text><text class="end word-${index}" x="480" y="${y}">${word}</text>`,
      )
      .join(""),
  css: `
.explain-turn-stretch-turn {
  .quiet { opacity: 0; }
  .line { stroke-width: 6; vector-effect: non-scaling-stroke; }
${all.map(({ name, states }) => `  .${name} { transform: ${states[3]}; }`).join("\n")}
}
.explain-turn-stretch-turn[data-live] {
${all.map(({ name }) => `  .${name} { animation: turn-stretch-turn-${name} var(--loop) var(--ease-in-out) infinite; }`).join("\n")}
${words.map((_, index) => `  .word-${index} { animation: turn-stretch-turn-word-${index} var(--loop) linear infinite; }\n  .past-${index} { animation: turn-stretch-turn-past-${index} var(--loop) linear infinite; }`).join("\n")}
}
${all
  .map(
    ({ name, states: [first, second, third, fourth] }) =>
      `@keyframes turn-stretch-turn-${name} { 0%, ${percent(phases.turn[0])} { transform: ${first}; } ${percent(phases.turn[1])}, ${percent(phases.stretch[0])} { transform: ${second}; } ${percent(phases.stretch[1])}, ${percent(phases.back[0])} { transform: ${third}; } ${percent(phases.back[1])}, 100% { transform: ${fourth}; } }`,
  )
  .join("\n")}
${words
  .map(
    ({ phase: [start] }, index) =>
      `@keyframes turn-stretch-turn-word-${index} { 0%, ${percent(start)} { opacity: 0; } ${percent(start + 0.03)}, 100% { opacity: 1; } }
@keyframes turn-stretch-turn-past-${index} { 0%, ${percent(start)} { opacity: 1; } ${percent(start + 0.03)}, 100% { opacity: 0; } }`,
  )
  .join("\n")}`,
} satisfies Explainer;
