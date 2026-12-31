import type { Explainer } from "../explain";

const lanes = 32;
const wide = 392;
const gap = 4;
const thick = (wide + gap) / lanes - gap;
const high = 34;
const pitch = 42;
/** The lanes that take the branch. The others wait, and then the two groups change places. */
const taken = "11101100011110100011011110010110";
const all = "1".repeat(lanes);
const other = [...taken].map((on) => (on === "1" ? "0" : "1")).join("");
const issues = [all, all, taken, other, all];

const draw = (mask: string, row: number) =>
  [...mask]
    .map((on, lane) =>
      on === "1"
        ? `M${(lane * (thick + gap) + thick / 2).toFixed(1)} ${row * pitch + thick / 2}v${high - thick}`
        : "",
    )
    .join("");
const from = 6;
const slice = 11;
const rest = 3;
const stops = (value: (row: number) => string) =>
  issues
    .map(
      (_, row) =>
        `${row === 0 ? "0%, " : ""}${from + row * slice}% { transform: ${value(row)}; } ${from + (row + 1) * slice - rest}% { transform: ${value(row + 1)}; }`,
    )
    .join(" ");
const depth = issues.length * pitch;

/** Each instruction moves all lanes one row. A branch takes two turns with some lanes off. */
export default {
  id: "warp-lanes",
  lesson: "gpu-execution-model",
  section: "One instruction, 32 lanes",
  after: 1,
  height: 236,
  seconds: 7,
  art:
    `<defs><clipPath id="warp-lanes-past"><rect class="past" x="-4" y="-4" width="488" height="${depth}"/></clipPath></defs>` +
    `<path class="line lane off" d="${issues.map((_, row) => draw(all, row)).join("")}"/>` +
    `<path class="line lane" clip-path="url(#warp-lanes-past)" d="${issues.map(draw).join("")}"/>` +
    `<path class="line head" d="M1.5 -4H390.5"/>` +
    `<g class="branch"><path class="line" d="M405 ${2 * pitch + 2}V${4 * pitch - 10}"/><text x="414" y="${3 * pitch + 2}">branch</text></g>` +
    `<text y="232"><tspan class="num">${lanes}</tspan><tspan class="quiet"> lanes</tspan></text>`,
  css: `
.explain-warp-lanes .lane { stroke-width: ${thick}; }
.explain-warp-lanes .off { stroke: var(--soft); }
.explain-warp-lanes .head { opacity: 0; }
.explain-warp-lanes[data-live] {
  .past { animation: warp-lanes-past var(--loop) var(--ease-in-out) infinite; }
  .head { animation: warp-lanes-head var(--loop) var(--ease-in-out) infinite, warp-lanes-end var(--loop) linear infinite; }
  .branch { animation: warp-lanes-branch var(--loop) linear infinite; }
}
@keyframes warp-lanes-past { ${stops((row) => `scaleY(${row / issues.length})`)} 100% { transform: none; } }
@keyframes warp-lanes-head { ${stops((row) => `translateY(${row * pitch}px)`)} 100% { transform: translateY(${depth}px); } }
@keyframes warp-lanes-end { 0%, 60% { opacity: 1; } 64%, 100% { opacity: 0; } }
@keyframes warp-lanes-branch { 0%, ${from + 2 * slice}% { opacity: 0; } ${from + 2 * slice + 4}%, 100% { opacity: 1; } }`,
} satisfies Explainer;
