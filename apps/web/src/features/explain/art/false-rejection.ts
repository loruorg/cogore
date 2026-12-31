import type { Explainer } from "../explain";

const pages = 50_000;
const defects = 0.02 * pages;
const caught = 0.8 * defects;
const lost = 0.03 * (pages - defects);
const flagged = caught + lost;
const precision = (100 * caught) / flagged;

const unit = 480 / pages;
/** The flagged pages stand together in the middle of the bar, the missed defects beside them. */
const hole = 240 - (flagged * unit) / 2;
const split = (480 * caught) / flagged;
const missed = (defects - caught) * unit;
const top = 26;
const high = 46;
const drop = top + high + 6;
const low = 136;
const count = (value: number) => value.toLocaleString("en");
const edge = (from: number, to: number) =>
  `<path class="rule edge" pathLength="1" d="M${from.toFixed(2)} ${drop}L${to} ${low}"/>`;
const small = `scaleX(${((flagged * unit) / 480).toFixed(4)})`;

/** A small share of the useful pages is larger than a large share of the few defects. */
export default {
  id: "false-rejection",
  lesson: "quality-filters",
  section: "Set the price of a false rejection",
  after: 1,
  height: 230,
  seconds: 7,
  art:
    `<text y="14"><tspan class="num">${count(pages)}</tspan><tspan class="quiet"> pages</tspan></text>` +
    `<text class="end" x="480" y="14"><tspan class="num">2</tspan><tspan class="quiet"> percent defective</tspan></text>` +
    `<rect class="soft" y="${top}" width="480" height="${high}" rx="8"/>` +
    `<rect class="ink" x="${hole - missed}" y="${top}" width="${defects * unit}" height="${high}"/>` +
    `<rect class="paper hole" x="${hole}" y="${top - 1}" width="${flagged * unit}" height="${high + 2}"/>` +
    edge(hole, 1) +
    edge(480 - hole, 479) +
    `<g class="flagged"><rect class="soft" y="${low}" width="480" height="${high}" rx="8"/><path class="ink" d="M8 ${low}H${split}v${high}H8a8 8 0 0 1 -8 -8v-${high - 16}a8 8 0 0 1 8 -8"/></g>` +
    `<g class="told"><text class="on-ink" x="14" y="${low + 29}"><tspan class="num">${count(caught)}</tspan> defects</text>` +
    `<text x="${split + 14}" y="${low + 29}"><tspan class="num">${count(lost)}</tspan> useful pages</text>` +
    `<text y="227"><tspan class="big num">${precision.toFixed(1)}%</tspan><tspan class="quiet" dx="8">precision</tspan></text></g>`,
  css: `
.explain-false-rejection .edge { stroke-dasharray: 1 2; }
.explain-false-rejection[data-live] {
  .hole { animation: false-rejection-hole var(--loop) linear infinite; }
  .flagged { animation: false-rejection-zoom var(--loop) var(--ease-in-out) infinite, false-rejection-hole var(--loop) linear infinite; }
  .edge { animation: false-rejection-edge var(--loop) var(--ease-in-out) infinite; }
  .told { animation: false-rejection-told var(--loop) linear infinite; }
}
@keyframes false-rejection-hole { 0%, 11.9% { opacity: 0; } 12%, 100% { opacity: 1; } }
@keyframes false-rejection-zoom {
  0%, 12% { transform: translate(${hole}px, ${top - low}px) ${small}; }
  25%, 28% { transform: translate(${hole}px, ${drop - low}px) ${small}; }
  50%, 100% { transform: translate(0, 0) scaleX(1); }
}
@keyframes false-rejection-edge {
  0%, 28% { stroke-dashoffset: 1; }
  50%, 100% { stroke-dashoffset: 0; }
}
@keyframes false-rejection-told { 0%, 50% { opacity: 0; } 55%, 100% { opacity: 1; } }`,
} satisfies Explainer;
