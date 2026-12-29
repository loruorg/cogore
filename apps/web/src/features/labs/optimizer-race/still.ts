import { outcome, plot, trace } from "../kit/plot";
import { initial, methods, type Point, race } from "./model";
export const x = (value: number) => 160 + 67 * value;
export const y = (value: number) => 110 - 86 * value;
const contours = Array.from({ length: 14 }, (_, i) => {
  const r = 0.36 * (i + 1);
  return `<ellipse cx="160" cy="110" rx="${67 * r}" ry="${(86 * r) / Math.sqrt(20)}" stroke="var(--copper)" opacity=".4" stroke-width=".8"/>`;
}).join("");
export const paths = (start: Point, rate: number) =>
  methods.map((method) => race(method, start, rate));
export function picture(runs: ReturnType<typeof paths>) {
  const art = runs
    .map(
      ({ path, stopped }, i) =>
        `<path d="${trace(path.length, (j) => [x(path[j]?.x ?? 0), y(path[j]?.y ?? 0)])}" stroke="var(${stopped ? "--hot" : i === 1 ? "--silk-muted" : "--silk"})" stroke-width="${i === 1 ? 3 : 2}" stroke-dasharray="${["none", "5 3", "1 4"][i]}" stroke-linecap="round" stroke-linejoin="round"/>`,
    )
    .join("");
  const scores = runs
    .map(
      ({ final, stopped }, i) =>
        `<div>${methods[i]}<b>${stopped ? "Stopped" : final.toFixed(4)}</b></div>`,
    )
    .join("");
  const passed = runs.every((run) => run.final < 0.05);
  const note = runs[0]?.stopped
    ? `SGD stopped at step ${(runs[0]?.path.length ?? 1) - 1}. Lower the rate.`
    : passed
      ? "Goal met. All three losses are below 0.05."
      : "Loss is too high. Change the rate.";
  return `${plot("Paths on a diagonal matrix. Loss is half of x squared plus ten times y squared.", contours + art, 220)}
 <div class="lab-optimizer-race-scores">${scores}</div>${outcome(passed, note)}`;
}
export function still() {
  return `<div class="lab-optimizer-race-body">
 <div class="lab-optimizer-race-caption">60 steps · Diagonal weights <span>½x² + 10y²</span></div>
 <div class="lab-optimizer-race-valley"><div data-picture role="status" aria-atomic="true">${picture(paths(initial, 0.11))}</div>
 <button type="button" disabled style="left:${x(initial.x) / 3.2}%;top:${y(initial.y)}px" aria-label="Start position"></button></div>
 <div class="lab-optimizer-race-tools"><label>Learning rate <b>0.110</b>
 <input name="rate" type="range" min="0.02" max="0.14" step="0.005" value="0.11" disabled></label>
 <button type="button" data-plot-action disabled>Reset</button></div>
 </div>`;
}
