import { heavy } from "../ease";
import type { Explainer } from "../explain";

/** Nine of ten requests have 100 tokens and one has 10,000. */
const short = 100;
const tall = 10_000;
const mean = 0.9 * short + 0.1 * tall;
const start = (short + tall) / 2;
const ends = [42, 444] as const;
const beam = 116;
const block = 20;
const from = 0.1;
const to = 0.56;

const place = (tokens: number) =>
  ends[0] + ((tokens - short) / (tall - short)) * (ends[1] - ends[0]);
const samples = Array.from({ length: 21 }, (_, step) => step / 20);
const at = (step: number) => from + (to - from) * step;
const support = (step: number) => start + (mean - start) * heavy(step);
/** The beam leans in proportion to the turning force about the support. */
const lean = (tokens: number) => {
  const force = 0.1 * (tall - tokens) - 0.9 * (tokens - short);
  const most = 0.1 * (tall - start) - 0.9 * (start - short);
  return (-8 * force) / most;
};
const hold = (tokens: number) => {
  const x = place(tokens).toFixed(1);
  return `translateX(${x}px) rotate(${+lean(tokens).toFixed(3)}deg) translateX(-${x}px)`;
};
const slide = (tokens: number) => `translateX(${place(tokens).toFixed(1)}px)`;
const frames = (name: string, draw: (tokens: number) => string) =>
  `@keyframes balance-point-${name} {0%{transform:${draw(start)}}${samples
    .map((step) => `${+(at(step) * 100).toFixed(2)}%{transform:${draw(support(step))}}`)
    .join("")}100%{transform:${draw(mean)}}}`;
const keys = samples.map((step) => `${at(step).toFixed(3)}:${support(step).toFixed(0)}`).join(" ");

const brick = (x: number, row: number) =>
  `<rect class="ink" x="${x}" y="${-6 - (row + 1) * (block + 2)}" width="${block}" height="${block}" rx="4"/>`;
const pile = Array.from({ length: 9 }, (_, index) =>
  brick(ends[0] - block / 2 + ((index % 3) - 1) * (block + 2), Math.floor(index / 3)),
).join("");

/** The mean is the point where the weights balance. No request stands there. */
export default {
  id: "balance-point",
  lesson: "probability-and-expectation",
  section: "Random variables and expectation",
  after: 3,
  height: 240,
  seconds: 7,
  art:
    `<g transform="translate(0 ${beam})"><g class="beam"><rect class="mid" x="0" y="-5" width="480" height="10" rx="5"/>${pile}${brick(ends[1] - block / 2, 0)}` +
    `<text class="num center" x="${ends[0]}" y="-84">100</text><text class="num center" x="${ends[1]}" y="-40">10,000</text></g>` +
    `<g class="support"><path class="ink" d="M-3 8Q0 4 3 8L23 42Q26 48 20 48H-20Q-26 48 -23 42Z"/><text class="big num center" y="94" data-keys="${keys}">1,090</text><text class="quiet center" y="118">tokens</text></g></g>`,
  css: `
.explain-balance-point {
  .beam { transform: ${hold(mean)}; }
  .support { transform: ${slide(mean)}; }
}
.explain-balance-point[data-live] {
  .beam { animation: balance-point-beam var(--loop) linear infinite; }
  .support { animation: balance-point-support var(--loop) linear infinite; }
}
${frames("beam", hold)}
${frames("support", slide)}`,
} satisfies Explainer;
