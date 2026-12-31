import type { Explainer } from "../explain";

/** The loss is 3.0 nats after 10^9 tokens and falls by 0.8 for each factor of 10. */
const loss = (decades: number) => 3 * 0.8 ** decades;
const low = loss(3);
const wide = 460;
const deep = 142;
const between = 12;
const x = (decades: number) => +(10 + (decades / 3) * wide).toFixed(1);
const y = (decades: number) => +(46 + (decades / 3) * deep).toFixed(1);

/** The way back from two log axes to two linear axes. */
const shift = (decades: number) => {
  const right = (10 ** decades - 1) / 999 - decades / 3;
  const down = (3 - loss(decades)) / (3 - low) - decades / 3;
  return `--x:${(right * wide).toFixed(1)}px;--y:${(down * deep).toFixed(1)}px`;
};

const trail = Array.from({ length: 3 * between + 1 }, (_, step) => step / between)
  .filter((decades) => !Number.isInteger(decades))
  .map(
    (decades) =>
      `<circle class="mid go" style="${shift(decades)}" cx="${x(decades)}" cy="${y(decades)}" r="3"/>`,
  )
  .join("");
const points = [
  { size: "10⁹ tokens", value: "3.0 nats", side: "", at: 0 },
  { size: "10¹⁰", value: "2.4", side: "center late", at: x(1) },
  { size: "10¹¹", value: "1.92", side: "center late", at: x(2) },
  { size: "10¹²", value: "1.54", side: "end", at: 480 },
]
  .map(
    ({ size, value, side, at }, decades) =>
      `<g class="go" style="${shift(decades)}"><circle class="ink" cx="${x(decades)}" cy="${y(decades)}" r="10"/>` +
      `<text class="${side}" x="${at}" y="${y(decades) - 22}">${value}</text></g>` +
      `<g class="go flat" style="${shift(decades)}"><text class="quiet ${side}" x="${at}" y="232">${size}</text></g>`,
  )
  .join("");

/** The same four points on linear axes, then on log axes. */
export default {
  id: "power-law-line",
  lesson: "logs-and-exponents",
  section: "Power laws are lines on log axes",
  after: 3,
  height: 238,
  seconds: 6,
  art: `${trail}<path class="line straight" pathLength="1" d="M${x(0)} ${y(0)}L${x(3)} ${y(3)}"/>${points}`,
  css: `
.explain-power-law-line .straight { stroke-width: 7; stroke-dasharray: 1; }
.explain-power-law-line[data-live] {
  .go { animation: power-law-line-go var(--loop) var(--ease-in-out) infinite; }
  .flat { animation-name: power-law-line-flat; }
  .late { animation: power-law-line-late var(--loop) linear infinite; }
  .straight { animation: power-law-line-straight var(--loop) var(--ease-in-out) infinite; }
}
@keyframes power-law-line-go {
  0%, 12% { transform: translate(var(--x), var(--y)); }
  48%, 100% { transform: none; }
}
@keyframes power-law-line-flat {
  0%, 12% { transform: translateX(var(--x)); }
  48%, 100% { transform: none; }
}
@keyframes power-law-line-late { 0%, 30% { opacity: 0; } 38%, 100% { opacity: 1; } }
@keyframes power-law-line-straight {
  0%, 51% { stroke-dashoffset: 1; }
  66%, 100% { stroke-dashoffset: 0; }
}`,
} satisfies Explainer;
