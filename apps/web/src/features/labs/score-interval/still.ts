import {
  base,
  dim,
  dot,
  faint,
  frame,
  good,
  ink,
  label,
  line,
  metrics,
  rows,
  sign,
  snapshot,
  svg,
  target,
} from "../environment-loop/view";
import { paired } from "./model";
export function picture(n: number, both: number, live = false) {
  const p = paired(n, both);
  const marks = rows(
    100,
    (i) => `<i data-match="${i < both ? 0 : i < 60 ? 1 : i < 125 - both ? 2 : 3}"></i>`,
  );
  const outcomes = [p.both, p.aOnly, p.bOnly, p.neither]
    .map(
      (v, i) =>
        `<div><i data-match="${i}"></i>${["Both pass", "A only", "B only", "Both fail"][i]}<b>${v}</b></div>`,
    )
    .join("");
  const x = (v: number) => 120 + 1000 * v;
  const color = p.lo > 0 ? good : ink;
  const bar = svg(
    344,
    82,
    "Approximate 95% interval in percentage points",
    line(20, 42, 320, 42, dim) +
      line(x(0), 6, x(0), 53, faint, 1.5) +
      line(x(p.lo), 42, x(p.hi), 42, color, 5) +
      [p.lo, p.hi]
        .map((v, i) => `<g data-travel="limit-${i}">${line(x(v), 31, x(v), 53, color, 4)}</g>`)
        .join("") +
      dot(x(p.gap), 42, 7, color) +
      dot(x(p.gap), 42, 3, base) +
      [-0.1, 0, 0.1, 0.2].map((v) => label(x(v), 75, sign(100 * v, 0), 17, faint)).join(""),
  );
  const art = `<div data-comparison>${target(live, "pair", "Change overlap in steps of five points", marks, "data-matrix")}<div data-counts>${outcomes}</div></div><div data-caption>One mark = ${n / 100} tasks · 95% interval in points</div>${bar}`;
  return frame(
    "lab-score-interval-scene",
    art,
    metrics(["Lower", sign(p.lo * 100, 1)], ["B minus A", "+5.0"], ["Upper", sign(p.hi * 100, 1)]),
    p.lo > 0
      ? "✓ The interval excludes zero. Only disagreements add squared differences."
      : "Zero is inside the interval. Select the grid to change overlap or add independent task pairs.",
    p.lo > 0,
  );
}
export const still = () =>
  snapshot(
    picture(400, 40),
    "B wins 100 pairs and loses 80. The gap is 20 ÷ 400 = 5 points. The paired interval uses the sample deviation of the differences and a normal approximation.",
  );
