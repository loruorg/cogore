import type { Explainer } from "../explain";

const steps = [20, 50, 100, 400];
const longest = 400;
const wide = 480 / longest;
/** The batch runs from 4 to 62 percent of the loop. The result stays until the fade. */
const from = 0.04;
const to = 0.62;

const used = (at: number) => steps.reduce((sum, length) => sum + Math.min(length, at), 0);
const at = (step: number) => (from + ((to - from) * step) / longest).toFixed(4);
const keys = (value: (step: number) => number) =>
  [1, 20, 35, 50, 75, 100, 130, 170, 220, 280, 340, 400]
    .map((step) => `${at(step)}:${value(step).toFixed(2)}`)
    .join(" ");

const rows = steps
  .map((length, row) => {
    const y = row * 42;
    const end = length * wide;
    const label =
      length < longest
        ? `<text class="num" x="${end + 10}" y="${y + 23}">${length}</text>`
        : `<text class="num on-ink end" x="470" y="${y + 23}">${length}</text>`;
    return (
      `<rect class="soft" y="${y}" width="480" height="34" rx="8"/>` +
      `<rect class="ink" y="${y}" width="${end}" height="34" rx="8"/>${label}`
    );
  })
  .join("");

/** Four requests in one static batch: three slots wait for the longest answer. */
export default {
  id: "static-batch",
  lesson: "continuous-batching",
  section: "Static batches waste slots",
  after: 2,
  height: 222,
  seconds: 7,
  art:
    `<defs><clipPath id="static-batch-past"><rect class="past" x="-4" y="-4" width="488" height="176"/></clipPath></defs>` +
    `<g clip-path="url(#static-batch-past)">${rows}</g>` +
    `<path class="line head" d="M0 -6V166"/>` +
    `<text class="big num" y="214" data-unit="%" data-keys="${keys((step) => (100 * used(step)) / (4 * step))}">36%</text>` +
    `<text class="end" x="480" y="212"><tspan class="num" data-keys="${keys(used)}">570</tspan><tspan class="quiet"> of </tspan><tspan class="num" data-keys="${keys((step) => 4 * step)}">1,600</tspan><tspan class="quiet"> slot-steps</tspan></text>`,
  css: `
.explain-static-batch .head { opacity: 0; }
.explain-static-batch[data-live] {
  .past { animation: static-batch-past var(--loop) linear infinite; }
  .head { animation: static-batch-head var(--loop) linear infinite; }
}
@keyframes static-batch-past {
  0%, ${from * 100}% { transform: scaleX(0); }
  ${to * 100}%, 100% { transform: scaleX(1); }
}
@keyframes static-batch-head {
  0%, ${from * 100}% { transform: translateX(0); opacity: 1; }
  ${to * 100}% { transform: translateX(480px); opacity: 1; }
  ${to * 100 + 4}%, 100% { transform: translateX(480px); opacity: 0; }
}`,
} satisfies Explainer;
