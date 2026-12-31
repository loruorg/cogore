import type { Explainer } from "../explain";

/** Positives in each group of five rows, in the order of the feature: 5 on the left, 35 right. */
const positives = [0, 1, 0, 0, 1, 0, 1, 0, 1, 1, 3, 4, 3, 4, 3, 4, 3, 4, 4, 3];
const tall = 5;
const pitch = 23;
const apart = 480 - pitch * positives.length;
const sum = (values: readonly number[]) => values.reduce((total, value) => total + value, 0);
const gini = (yes: number, rows: number) => 1 - (yes / rows) ** 2 - (1 - yes / rows) ** 2;
const all = sum(positives);
const rows = positives.length * tall;
const before = gini(all, rows);
/** The mean impurity of the two parts when the cut stands behind `cut` groups. */
const after = (cut: number) => {
  const left = cut * tall;
  const yes = sum(positives.slice(0, cut));
  return (left * gini(yes, left) + (rows - left) * gini(all - yes, rows - left)) / rows;
};
const cuts = positives.slice(1).map((_, index) => index + 1);
const best = cuts.reduce((low, cut) => (after(cut) < after(low) ? cut : low));

const scan = [0.05, 0.47] as const;
const home = [0.52, 0.64] as const;
const split = [0.66, 0.74] as const;
const place = (cut: number) => cut * pitch;
/** When the scan passes the last row before a cut. */
const reach = (cut: number) => scan[0] + ((scan[1] - scan[0]) * cut) / cuts.length;
/** When the knife passes half a group before a cut on the way back, by the curve of the move. */
const back = (cut: number) => {
  const share = (cuts.length - cut - 0.5) / (cuts.length - best);
  let t = 0;
  for (let step = 0.5; step > 0.0001; step /= 2)
    if ((t + step) ** 2 * (3 - 2 * (t + step)) < share) t += step;
  return home[0] + (home[1] - home[0]) * t;
};
const jump = (time: number, from: number, to: number) =>
  `${time.toFixed(4)}:${from.toFixed(3)} ${time.toFixed(4)}:${to.toFixed(3)}`;
const keys = [
  `0:${before}`,
  ...cuts.map((cut) => jump(reach(cut), cut === 1 ? before : after(cut - 1), after(cut))),
  ...cuts
    .filter((cut) => cut >= best && cut < cuts.length)
    .reverse()
    .map((cut) => jump(back(cut), after(cut + 1), after(cut))),
].join(" ");

const dots = (first: number, last: number, yes: boolean) =>
  positives
    .map((count, group) =>
      group < first || group >= last
        ? ""
        : Array.from({ length: tall }, (_, row) =>
            // The place in the group has no meaning, so positives start at a different row in each.
            (row * 2 + group * 3) % tall < count === yes
              ? `M${group * pitch + pitch / 2} ${row * pitch + pitch / 2}h0`
              : "",
          ).join(""),
    )
    .join("");
const half = (side: string, first: number, last: number) =>
  `<g class="${side}"><path class="dots no" d="${dots(first, last, false)}"/><path class="dots yes" d="${dots(first, last, true)}"/></g>`;

const high = tall * pitch;
const bars = cuts
  .map((cut) => {
    const shape = `d="M${place(cut)} ${high + 74}v${(-(before - after(cut)) * 300).toFixed(1)}"/>`;
    return `<path class="gain" ${shape}${cut === best ? `<path class="gain best result" ${shape}` : ""}`;
  })
  .join("");

/** The cut tries every threshold, then goes back to the one that lowers the impurity most. */
export default {
  id: "tree-cut",
  lesson: "trees-and-boosting",
  section: "A tree cuts the table",
  after: 2,
  height: 258,
  seconds: 8,
  art:
    `<defs><clipPath id="tree-cut-seen"><rect class="seen" x="-20" y="${high}" width="500" height="80"/></clipPath></defs>` +
    `<g transform="translate(${apart / 2})">${half("low", 0, best)}${half("high", best, positives.length)}` +
    `<g clip-path="url(#tree-cut-seen)">${bars}</g>` +
    `<g class="knife"><path class="line halo" d="M0 -4V${high + 6}"/><path class="line" d="M0 -4V${high + 6}"/></g></g>` +
    `<text y="250"><tspan class="big num" data-digits="2" data-keys="${keys}">0.30</tspan><tspan class="quiet" dx="10">Gini</tspan></text>` +
    `<text class="end result" x="480" y="250"><tspan class="quiet">gain </tspan><tspan class="num">0.18</tspan></text>`,
  css: `
.explain-tree-cut {
  .dots { fill: none; stroke: var(--silk); stroke-width: 17; stroke-linecap: round; }
  .dots.no { stroke: var(--soft); }
  .gain { fill: none; stroke: var(--soft); stroke-width: 15; }
  .halo { stroke: var(--mask); stroke-width: 9; }
  .best { stroke: var(--silk); }
  .low { transform: translateX(${-apart / 2}px); }
  .high { transform: translateX(${apart / 2}px); }
  .knife { transform: translateX(${place(best)}px); }
}
.explain-tree-cut[data-live] {
  .seen { animation: tree-cut-seen var(--loop) linear infinite; }
  .knife { animation: tree-cut-knife var(--loop) linear infinite; }
  .low { animation: tree-cut-low var(--loop) cubic-bezier(.3333, 0, .6667, 1) infinite; }
  .high { animation: tree-cut-high var(--loop) cubic-bezier(.3333, 0, .6667, 1) infinite; }
  .result { animation: tree-cut-result var(--loop) linear infinite; }
}
@keyframes tree-cut-seen { 0%, ${scan[0] * 100}% { transform: translateX(-480px); } ${scan[1] * 100}% { transform: translateX(${place(cuts.length) + 10 - 480}px); } 50%, 100% { transform: none; } }
@keyframes tree-cut-knife { 0%, ${scan[0] * 100}% { transform: none; } ${scan[1] * 100}%, ${home[0] * 100}% { transform: translateX(${place(cuts.length)}px); animation-timing-function: cubic-bezier(.3333, 0, .6667, 1); } ${home[1] * 100}%, 100% { transform: translateX(${place(best)}px); } }
@keyframes tree-cut-low { 0%, ${split[0] * 100}% { transform: none; } ${split[1] * 100}%, 100% { transform: translateX(${-apart / 2}px); } }
@keyframes tree-cut-high { 0%, ${split[0] * 100}% { transform: none; } ${split[1] * 100}%, 100% { transform: translateX(${apart / 2}px); } }
@keyframes tree-cut-result { 0%, ${home[1] * 100}% { opacity: 0; } ${split[1] * 100}%, 100% { opacity: 1; } }`,
} satisfies Explainer;
