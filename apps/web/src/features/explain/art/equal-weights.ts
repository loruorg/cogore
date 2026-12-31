import type { Explainer } from "../explain";

const wide = 6144;
/** Three matrices share the weights of two, so each gets two thirds of the features. */
const gated = (wide * 2) / 3;
const keep = (480 * gated) / wide;
const cut = 480 - keep;
const row = 52;
const weights = 2 * 1536 * wide;

const count = (features: number) => features.toLocaleString("en");
const bar = (kind: string, x: number, line: number, width: number) =>
  `<rect class="${kind}" x="${x}" y="${line * row}" width="${width}" height="44" rx="8"/>`;
const label = (kind: string, line: number, end: number, features: number) =>
  `<text class="num end ${kind}" x="${end - 14}" y="${line * row + 28}">${count(features)}</text>`;

/** Two matrices become three with the same area: the cut thirds make the matrix of the gate. */
export default {
  id: "equal-weights",
  lesson: "feed-forward-and-gating",
  section: "Match weights before comparing results",
  after: 1,
  height: 200,
  seconds: 7,
  art:
    [0, 1]
      .map(
        (line) =>
          `<g class="after">${bar("soft", keep, line, cut)}${label("quiet", line, 480, wide)}${bar("ink", 0, line, keep)}${label("on-ink", line, keep, gated)}</g>`,
      )
      .join("") +
    // The pieces stand where the motion takes them.
    `<g class="pieces">${bar("ink first", 0, 2, cut)}${bar("ink second", cut, 2, cut)}</g>` +
    `<g class="joined">${bar("ink", 0, 2, keep)}<text class="on-ink" x="14" y="${2 * row + 28}">gate</text>${label("on-ink", 2, keep, gated)}</g>` +
    [0, 1]
      .map(
        (line) =>
          `<g class="before">${bar("ink", 0, line, 480)}${label("on-ink", line, 480, wide)}</g>`,
      )
      .join("") +
    `<text y="196"><tspan class="big num">${count(weights)}</tspan><tspan class="quiet" dx="8">weights</tspan></text>` +
    `<text class="end before" x="480" y="196">GELU</text><text class="end after" x="480" y="196">SwiGLU</text>`,
  css: `
.explain-equal-weights :is(.before, .pieces) { opacity: 0; }
.explain-equal-weights[data-live] {
  .before { animation: equal-weights-before var(--loop) linear infinite; }
  .after { animation: equal-weights-after var(--loop) linear infinite; }
  .pieces { animation: equal-weights-pieces var(--loop) linear infinite; }
  .joined { animation: equal-weights-joined var(--loop) linear infinite; }
  .first { animation: equal-weights-first var(--loop) var(--ease-in-out) infinite; }
  .second { animation: equal-weights-second var(--loop) var(--ease-in-out) infinite; }
}
@keyframes equal-weights-before { 0%, 14% { opacity: 1; } 14.01%, 100% { opacity: 0; } }
@keyframes equal-weights-after { 0%, 14% { opacity: 0; } 14.01%, 100% { opacity: 1; } }
@keyframes equal-weights-pieces { 0%, 14% { opacity: 0; } 14.01%, 61% { opacity: 1; } 61.01%, 100% { opacity: 0; } }
@keyframes equal-weights-joined { 0%, 61% { opacity: 0; } 61.01%, 100% { opacity: 1; } }
@keyframes equal-weights-first {
  0%, 18% { transform: translate(${keep}px, -${row}px); }
  30% { transform: translate(${keep}px, 0); }
  45%, 100% { transform: none; }
}
@keyframes equal-weights-second {
  0%, 32% { transform: translate(${keep - cut}px, -${2 * row}px); }
  47% { transform: translate(${keep - cut}px, 0); }
  60%, 100% { transform: none; }
}`,
} satisfies Explainer;
