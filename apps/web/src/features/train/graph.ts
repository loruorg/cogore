import { type Point, par } from "./game";

export function line(points: Point[], top = 4) {
  return points
    .map(
      ([x, y], i) =>
        `${i ? "L" : "M"}${(x * 1000).toFixed(2)} ${((200 * (top - y)) / (top - 1)).toFixed(2)}`,
    )
    .join("");
}

export function draw(root: HTMLElement, curve: Point[], previous: Point[][]) {
  const top = Math.max(4, Math.ceil(Math.max(...curve.map(([, loss]) => loss))));
  const graph = root.querySelector("svg[data-chart]");
  graph?.querySelector("[data-curve]")?.setAttribute("d", line(curve, top));
  graph
    ?.querySelector("[data-past]")
    ?.setAttribute("d", previous.map((c) => line(c, top)).join(" "));
  const max = root.querySelector("[data-max]");
  if (max) max.textContent = String(top);
  const mark = root.querySelector<HTMLElement>("[data-mark]");
  if (mark) mark.style.top = `${(100 * (top - par)) / (top - 1)}%`;
}

/** The two runs can have different step counts. Compare at equal fractions of the budget. */
export function referenceLoss(curve: Point[], fraction: number) {
  const i = curve.findIndex(([x]) => x >= fraction);
  if (i < 0) return curve.at(-1)?.[1];
  const next = curve[i];
  const prior = curve[i - 1];
  if (!next || !prior || next[0] === prior[0]) return next?.[1];
  return prior[1] + ((next[1] - prior[1]) * (fraction - prior[0])) / (next[0] - prior[0]);
}
