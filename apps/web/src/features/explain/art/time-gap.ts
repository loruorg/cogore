import { ease } from "../ease";
import type { Explainer } from "../explain";

/** Pixels for a day. The test period starts at the wall, and a label looks 30 days ahead. */
const day = 4.5;
const wall = 312;
const label = 30;
const before = 10;
const pull = [0.44, 0.68] as const;

const at = (value: number) => +value.toFixed(4);
const percent = (value: number) => `${+(value * 100).toFixed(2)}%`;
/** Days between the last training row and the wall while the training period pulls back. */
const cut = (t: number) => label * ease(t);
/** The edge of the training period reaches the row when the cut is `before` days wide. */
const touch = 0.387;
const moments = [0, 0.15, 0.27, touch, 0.45, 0.52, 0.6, 0.68, 0.76, 0.84, 0.92, 1];
const frames = (move: (t: number) => number) =>
  moments
    .map(
      (t) =>
        `${percent(pull[0] + (pull[1] - pull[0]) * t)} { transform: translateX(${at(move(t))}px); }`,
    )
    .join(" ");
const row = (t: number) => Math.max(before, cut(t));
const overlap = moments
  .map((t) => `${at(pull[0] + (pull[1] - pull[0]) * t)}:${at(label - row(t))}`)
  .join(" ");

const wide = label * day;
const flag = (color: string) =>
  `<g class="row"><path class="${color}" d="M-6 0H0V104H-6Z"/><g clip-path="url(#time-gap-open)"><rect class="${color} look" x="-14" y="104" width="${wide + 14}" height="60" rx="8"/></g></g>`;

/** A label window of 30 days crosses into the test period until a gap of 30 days opens. */
export default {
  id: "time-gap",
  lesson: "splits-and-leakage",
  section: "Time needs a gap",
  after: 1,
  height: 180,
  seconds: 7,
  art:
    `<defs><clipPath id="time-gap-train"><rect width="480" height="80" rx="8"/></clipPath>` +
    `<clipPath id="time-gap-open"><path d="M-6 100H480V170H-6Z"/></clipPath>` +
    `<clipPath id="time-gap-wall"><path d="M${wall} -4H700V180H${wall}Z"/></clipPath></defs>` +
    `<g clip-path="url(#time-gap-train)"><rect class="soft cut" x="-200" width="${wall + 200}" height="80" rx="8"/></g>` +
    `<rect class="soft" x="${wall}" width="${480 - wall}" height="80" rx="8"/>` +
    `<text x="16" y="47">train</text><text x="${wall + 18}" y="47">test</text>` +
    `<text class="quiet center gap" x="${wall - wide / 2}" y="47">gap</text>` +
    `<g transform="translate(${wall})">${flag("ink")}</g>` +
    `<g clip-path="url(#time-gap-wall)"><g transform="translate(${wall})">${flag("hot")}</g></g>` +
    `<g transform="translate(${wall})"><g class="row"><text class="quiet end" x="-20" y="140">label</text>` +
    `<text class="on-ink center clear" x="${wide / 2}" y="140">30 days</text>` +
    `<text class="on-ink center late" x="${(before + label) * 0.5 * day}" y="140"><tspan data-keys="0:20 ${overlap} 1:0">0</tspan> days</text>` +
    `<path class="line ok clear" d="M${wide + 18} 135l6 7 12-15"/>` +
    `<path class="line hot late" d="M${wide + 18} 128l13 13M${wide + 31} 128l-13 13"/></g></g>` +
    `<path class="line" d="M${wall} -6V174"/>`,
  css: `
.explain-time-gap {
  .cut, .row { transform: translateX(${-wide}px); }
  .late { opacity: 0; }
  .line.clear, .line.late { stroke-width: 4; }
}
.explain-time-gap[data-live] {
  .cut { animation: time-gap-cut var(--loop) linear infinite; }
  .row { animation: time-gap-row var(--loop) linear infinite; }
  .look { animation: time-gap-look var(--loop) cubic-bezier(.3333, 0, .6667, 1) infinite; }
  .late { animation: time-gap-late var(--loop) linear infinite; }
  .clear { animation: time-gap-clear var(--loop) linear infinite; }
  .gap { animation: time-gap-gap var(--loop) linear infinite; }
}
@keyframes time-gap-cut { 0% { transform: none; } ${frames((t) => -cut(t) * day)} 100% { transform: translateX(${-wide}px); } }
@keyframes time-gap-row { 0% { transform: translateX(${-before * day}px); } ${frames((t) => -row(t) * day)} 100% { transform: translateX(${-wide}px); } }
@keyframes time-gap-look { 0%, 6% { transform: translateX(${-wide - 6}px); } 24%, 100% { transform: none; } }
@keyframes time-gap-late { 0%, 22% { opacity: 0; } 25%, 52% { opacity: 1; } 56%, 100% { opacity: 0; } }
@keyframes time-gap-clear { 0%, 65% { opacity: 0; } 70%, 100% { opacity: 1; } }
@keyframes time-gap-gap { 0%, 56% { opacity: 0; } 64%, 100% { opacity: 1; } }`,
} satisfies Explainer;
