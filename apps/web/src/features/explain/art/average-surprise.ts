import type { Explainer } from "../explain";

/** The width of a block is the probability and its height is the surprise in bits. */
const outcomes = [
  { name: "1/2", p: 1 / 2 },
  { name: "1/4", p: 1 / 4 },
  { name: "1/8", p: 1 / 8 },
  { name: "1/8", p: 1 / 8 },
];
const surprise = (p: number) => -Math.log2(p);
const entropy = outcomes.reduce((sum, { p }) => sum + p * surprise(p), 0);
const bit = 58;
const floor = 200;
const gap = 4;

let edge = 0;
const blocks = outcomes
  .map(({ name, p }) => {
    const x = edge;
    edge += p * (480 + gap);
    const width = p * (480 + gap) - gap;
    const high = surprise(p);
    const y = floor - high * bit;
    const label = (tone: string) =>
      `<text class="num center ${tone}" x="${x + width / 2}" y="${y - 10}">${high}</text>`;
    // The level covers the label of the first block, so that label turns to paper.
    const covered =
      high < entropy
        ? `<g class="over"><path class="rule" d="M${x} ${y}h${width}"/>${label("on-ink")}</g>`
        : "";
    const full = Math.max(high, entropy);
    const cut = (level: number) => `${+((full - level) * bit).toFixed(1)}px`;
    return (
      `<rect class="soft" x="${x}" y="${y}" width="${width}" height="${high * bit}" rx="6"/>${label("")}` +
      `<rect class="ink level" style="--from:${cut(high)};--to:${cut(entropy)}" x="${x}" y="${floor - full * bit}" width="${width}" height="${full * bit}"/>${covered}` +
      `<text class="center" x="${x + width / 2}" y="${floor + 26}">${name}</text>`
    );
  })
  .join("");

/** The surprise of each outcome runs out to one level: the mean. */
export default {
  id: "average-surprise",
  lesson: "entropy-and-kl",
  section: "Entropy is the average surprise",
  after: 3,
  height: 232,
  seconds: 6,
  art: `${blocks}<g class="mean"><text y="${floor - entropy * bit - 16}"><tspan class="big num">1.75</tspan><tspan class="quiet"> bits</tspan></text></g>`,
  css: `
.explain-average-surprise .level { clip-path: inset(var(--to) 0 0 round 6px); }
.explain-average-surprise[data-live] {
  .level { animation: average-surprise-level var(--loop) var(--ease-in-out) infinite; }
  .over { animation: average-surprise-over var(--loop) linear infinite; }
  .mean { animation: average-surprise-mean var(--loop) linear infinite; }
}
@keyframes average-surprise-level {
  0%, 22% { clip-path: inset(var(--from) 0 0 round 6px); }
  52%, 100% { clip-path: inset(var(--to) 0 0 round 6px); }
}
@keyframes average-surprise-over { 0%, 37.5% { opacity: 0; } 38.5%, 100% { opacity: 1; } }
@keyframes average-surprise-mean { 0%, 50% { opacity: 0; } 57%, 100% { opacity: 1; } }`,
} satisfies Explainer;
