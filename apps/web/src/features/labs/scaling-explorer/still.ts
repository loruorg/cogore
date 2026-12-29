import { short } from "../kit/format";
import { outcome, plot, trace } from "../kit/plot";
import { contour, minimum, optimum, point } from "./model";
export const at = (step: number) => 1e9 * 2 ** (step / 25);
const x = (n: number) => 12 + 74 * Math.log2(n / 1e9);
const y = (d: number) => 12 + 44 * Math.log2(1e12 / d);
const levels = [
  2.32,
  2.28,
  2.25,
  2.22,
  2.2,
  minimum + 0.01,
  minimum,
  2.16,
  2.14,
  2.12,
  2.1,
  2.08,
  2.06,
  2.04,
];
const contours = levels
  .map((level) => {
    const line = trace(101, (i) => [
      x(at(i)),
      Math.max(-5, Math.min(205, y(contour(at(i), level)))),
    ]);
    return `<path d="${line}L308 -5H12Z" fill="var(--silk)" opacity=".035"/><path d="${line}" stroke="var(--silk)" opacity="${level === minimum ? 0.85 : 0.32}" stroke-width="${level === minimum ? 1.75 : 0.7}"/>`;
  })
  .join("");

export function picture(step: number) {
  const p = point(at(step));
  const label = `${short(p.n)} parameters, ${short(p.d)} tokens`;
  const best = point(optimum);
  const art = `${contours}
 <path d="M12 12L308 188" stroke="var(--silk)" stroke-width="2" stroke-dasharray="5 4"/>
 <path d="M-5 -5L5 5M-5 5L5 -5" transform="translate(${x(optimum)} ${y(best.d)})" stroke="var(--silk)" stroke-width="2"/>
 <path d="M12 ${y(p.d)}H${x(p.n)}V188" stroke="var(--silk-muted)" stroke-dasharray="2 3"/>`;
  const hint = p.pass
    ? "Goal met. Fewer weights cut inference cost."
    : p.n >= optimum
      ? "Use fewer parameters to cut inference cost."
      : "Loss is too high. Increase the model size.";
  return `<div class="lab-scaling-explorer-top"><b>${short(p.d)} tokens</b><span>6 × 10²¹ FLOPs · log axes</span></div>
 <div class="lab-scaling-explorer-map">${plot(label, art, 200)}<i aria-hidden="true" style="left:${x(p.n) / 3.2}%;top:${y(p.d) / 2}%"></i></div>
 <div class="lab-scaling-explorer-scale">1B <b>${short(p.n)} parameters</b> 16B</div>
 <div class="lab-scaling-explorer-cost"><div>Loss in nats<strong>${p.loss.toFixed(4)}</strong></div><div>FLOPs per token<strong>${short(p.inference)}</strong></div></div>
 <div class="lab-scaling-explorer-minimum">× Minimum ${minimum.toFixed(4)} at ${short(optimum)} parameters.</div>
 ${outcome(p.pass, hint)}`;
}
export function still() {
  return `<div class="lab-scaling-explorer-body"><div data-picture role="status" aria-atomic="true">${picture(80)}</div>
 <input type="range" min="0" max="100" value="80" name="parameters" aria-label="Parameters on the compute line" disabled></div>`;
}
