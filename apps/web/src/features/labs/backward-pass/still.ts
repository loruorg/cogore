import {
  base,
  dot,
  faint,
  frame,
  good,
  ink,
  label,
  line,
  metrics,
  sign,
  snapshot,
  svg,
  target,
} from "../environment-loop/view";
import { pass } from "./model";
export function picture(x: number, w: number, phase: number, live = false) {
  const m = pass(x, w);
  const back = phase > 0;
  const edge = (x1: number, y1: number, x2: number, y2: number, active: boolean) => {
    const angle = (Math.atan2(y2 - y1, x2 - x1) * 180) / Math.PI + (active ? 180 : 0);
    const tone = active ? ink : faint;
    return `${line(x1, y1, x2, y2, tone, active ? 3 : 1.7)}<path d="M-5 -5L4 0 -5 5" transform="translate(${(x1 + x2) / 2} ${(y1 + y2) / 2}) rotate(${angle})" fill="none" stroke="${tone}" stroke-width="2.5"/>`;
  };
  const node = (cx: number, cy: number, v: number) =>
    dot(cx, cy, 28, ink) + label(cx, cy + 5, String(v), 16, base);
  const edges =
    edge(40, 123, 155, 53, phase === 3) +
    edge(40, 123, 155, 193, phase === 3) +
    edge(155, 53, 270, 123, phase >= 2) +
    edge(155, 193, 270, 123, phase >= 2);
  const exact = (v: number) => sign(v, 3).replace(/\.?0+$/, "");
  const gradient = (left: number, top: number, v: number) => label(left, top, exact(v), 16, good);
  const feedback =
    (phase >= 2 ? gradient(233, 48, m.dy) + gradient(233, 202, m.dy) : "") +
    (phase === 3 ? gradient(77, 48, m.top) + gradient(77, 202, m.bottom) : "");
  const pulse = (branch: number) => {
    const x = phase === 3 ? 40 : phase === 2 ? 155 : 270;
    const y = phase === 2 ? 123 + branch * 70 : 123;
    return `<circle data-travel="branch-${branch}" cx="${x}" cy="${y}" r="31" stroke="${back ? good : "none"}" stroke-width="3" fill="none"/>`;
  };
  const diagram = svg(
    310,
    247,
    "The square and the product share input x. Their sum is y.",
    edges +
      node(40, 123, x) +
      node(155, 53, m.square) +
      node(155, 193, m.product) +
      node(270, 123, m.y) +
      label(40, 86, "x") +
      label(155, 17, "x²") +
      label(155, 239, "w × x") +
      label(270, 86, "y") +
      pulse(-1) +
      pulse(1) +
      feedback,
  );
  const inputs = live
    ? target(true, "x", `Change input x, now ${x}`, "<b>+</b>", "data-node") +
      target(true, "w", `Change weight w, now ${w}`, "<b>−</b>", "data-node")
    : "";
  const art = `<div data-graph>${diagram}${inputs}</div><div data-caption>y = x² + w × x · Loss = (y − 2)² ÷ 2 · ${back ? "← Gradients" : "Values →"}</div>`;
  const note =
    phase === 0
      ? "Select x or w × x to change a value. Send the gradients back through both paths."
      : phase === 1
        ? "Start at the loss. The gradient at y equals y minus 2."
        : phase === 2
          ? "The sum sends the full gradient to each branch. Each branch has a different local slope."
          : m.dx === 0 && m.loss > 0
            ? "✓ The two contributions cancel. The loss is still positive."
            : `At x, add ${exact(m.top)} and ${exact(m.bottom)}. Change the weight to cancel the two paths.`;
  return frame(
    "lab-backward-pass-scene",
    art,
    metrics(
      ["Loss", Number(m.loss.toFixed(3))],
      ["At y", back ? exact(m.dy) : "?"],
      ["At x", phase === 3 ? exact(m.dx) : "?"],
    ),
    note,
    phase === 3 && m.dx === 0 && m.loss > 0,
  );
}
export const still = () =>
  snapshot(
    picture(1, -2, 3),
    "At x = 1 and w = −2, each branch receives −3. The two paths send −6 and +6 to x. Their sum is zero, even though the loss is 4.5.",
  );
