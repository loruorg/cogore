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
} from "../environment-loop/view";
import { objective } from "./model";

export function picture(r: number, e: number) {
  const { positive, negative, mean } = objective(r, e);
  const peak = 1 + e;
  const solved = Math.abs(r - peak) < 1e-6;
  const x = (v: number) => 20 + 132 * v;
  const y = (v: number) => 113 - 96 * v;
  const shoulder = objective(1 - e, e).mean;
  const best = objective(peak, e).mean;
  const top = x(peak);
  const chart = svg(
    304,
    188,
    "Mean objective against probability ratio. The peak is at the right edge of the clip range.",
    `<rect x="${x(1 - e)}" y="20" width="${264 * e}" height="140" fill="var(--mask-sunken)" rx="6"/>
 <path d="M20 ${y(objective(0, e).mean)} L${x(1 - e)} ${y(shoulder)} L${top} ${y(best)} L284 ${y(objective(2, e).mean)}" fill="none" stroke="${ink}" stroke-linejoin="round" stroke-width="4"/>` +
      line(20, 113, 284, 113, faint, 1) +
      line(x(r), y(mean), x(r), 159, faint, 1.5) +
      label(top, y(best) - 18, `Peak ${peak.toFixed(2)}`, 15) +
      dot(top, y(best), 6, ink) +
      dot(top, y(best), 3, base) +
      `<g data-travel="ratio">${dot(x(r), y(mean), 16, base)}${dot(x(r), y(mean), 13, solved ? good : ink)}${line(x(r) - 6, y(mean), x(r) + 6, y(mean), base, 2.5)}</g>` +
      [0, 0.5, 1, 1.5, 2].map((v) => label(x(v), 182, String(v), 15, faint)).join(""),
  );
  const track = (key: string, value: number) =>
    `<div data-term><b>${key}</b><span><i style="transform:scaleX(${Math.abs(value) / 3})"></i></span><b>${sign(value)}</b></div>`;
  return frame(
    "lab-clip-ratio-scene",
    `<div data-drag>${chart}</div>${track("+2", positive.value)}${track("−1", negative.value)}`,
    metrics(["Ratio", r.toFixed(2)], ["Mean", sign(mean)], ["Maximum", sign(best)]),
    solved
      ? "✓ The positive term stops rising here. The negative term keeps falling."
      : positive.flat
        ? "The positive term is flat. Move left to reduce the penalty."
        : negative.flat
          ? "The negative term is flat. Move right to raise the positive term."
          : "Both terms change. Move right until the positive term stops.",
    solved,
  );
}
export const still = () =>
  snapshot(
    picture(1.6, 0.2),
    "For advantages +2 and −1 the mean is highest at a probability ratio of 1.20 when the clip width is 0.20.",
  );
