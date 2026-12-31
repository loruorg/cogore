import type { Explainer } from "../explain";

const digits = "0731504";
const gap = 8;
const tile = (480 + gap) / digits.length;
const high = 60;
const round = 12;
/** The tops of the two numbers. */
const upper = 24;
const lower = 134;

const arc = (x: number, y: number) => `a${round} ${round} 0 0 0 ${x} ${y}`;
/** The left side of a group. One unit more at each end covers the soft edge of the bar. */
const start = `v1${arc(-round, round)}v${high - 2 * round}${arc(round, round)}v1`;
const end = `v-1${arc(round, -round)}v-${high - 2 * round}${arc(-round, -round)}z`;
/** A cut between two digits rounds the corners of the groups beside it. */
const cut = (place: number, y: number) => {
  const wide = 2 * round + gap;
  return `<path class="paper" d="M${(place * tile - gap - round).toFixed(2)} ${y - 1}h${wide}${start}h-${wide}${end}"/>`;
};
/** Hides the digits that did not arrive yet. */
const cover = (y: number) => `<path class="paper" d="M${round} ${y - 1}${start}H-160V${y - 1}z"/>`;
const number = (y: number) =>
  `<rect class="ink" y="${y}" width="480" height="${high}" rx="${round}"/>` +
  [...digits]
    .map(
      (digit, i) =>
        `<text class="big num on-ink center" x="${((i + 0.5) * tile - gap / 2).toFixed(2)}" y="${y + 43}">${digit}</text>`,
    )
    .join("");

/** New digits arrive at the left. Groups from the left all change, groups from the right stay. */
export default {
  id: "digit-groups",
  lesson: "tokenizer-design",
  section: "Decide where numbers can split",
  after: 1,
  height: 194,
  seconds: 7,
  art:
    `<defs><clipPath id="digit-groups-page"><rect y="-4" width="480" height="202"/></clipPath></defs>` +
    `<g clip-path="url(#digit-groups-page)">${number(upper)}${number(lower)}${cut(1, lower)}${cut(4, lower)}` +
    `<g class="edge">${cover(upper)}${cover(lower)}${cut(3, upper)}${cut(6, upper)}</g></g>` +
    `<text class="quiet" y="14">From the left</text><text class="quiet" y="124">From the right</text>`,
  css: `
.explain-digit-groups[data-live] .edge { animation: digit-groups-grow var(--loop) var(--ease-in-out) infinite; }
@keyframes digit-groups-grow {
  0%, 13% { transform: translateX(${(2 * tile).toFixed(2)}px); }
  28%, 42% { transform: translateX(${tile.toFixed(2)}px); }
  57%, 100% { transform: none; }
}`,
} satisfies Explainer;
