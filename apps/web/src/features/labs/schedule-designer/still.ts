import { outcome, plot, stillSegments, trace } from "../kit/plot";
import { initial, rate, type Schedule, train } from "./model";
export const x = (step: number) => 12 + step * 2.96;
export const y = (rate: number) => 144 - 420 * rate;
export function picture(s: Schedule) {
  const run = train(s);
  const line = trace(101, (t) => [x(t), y(rate(s, t))]);
  const rateArt = `<path d="M12 60H308" stroke="var(--copper)" stroke-dasharray="3 4"/><path d="${line}Z" fill="var(--silk)" opacity=".09"/><path d="${line}" stroke="var(--silk)" stroke-width="2.6"/>
 <path d="M${x(s.warmup)} ${y(s.peak)}V144M${x(s.decay)} ${y(s.peak)}V144" stroke="var(--silk-muted)" stroke-dasharray="3 3"/>`;
  const ly = (v: number) => 6 + 17 * (2 - Math.log10(v));
  const lossArt = `<path d="M12 ${ly(0.01)}H308" stroke="var(--silk-muted)" stroke-dasharray="3 3"/>
 <path d="${trace(run.losses.length, (i) => [x(i), ly(run.losses[i] ?? 0)])}" stroke="var(${run.stopped ? "--hot" : "--silk"})" stroke-width="2.5"/>`;
  const message = run.stopped
    ? `Run stopped at step ${run.losses.length - 1}. Loss exceeded 100.`
    : run.pass
      ? "Goal met. Small final steps reduce the effect of noise."
      : "Start decay earlier or lower the peak rate.";
  return `<span class="lab-schedule-designer-limit">Limit 0.20 · Loss 5x² · Noise variance 4</span>${plot("Learning rate from step 0 to 100", rateArt, 150)}
 <div class="lab-schedule-designer-labels">Warmup ${s.warmup} <b>Peak ${s.peak.toFixed(2)}</b> Decay ${100 - s.decay}</div>
 <div class="lab-schedule-designer-labels">Expected loss · log scale <b>${run.stopped ? "Stopped" : run.loss.toFixed(4)}</b></div>
 ${plot("Expected loss. The dashed goal line is 0.01.", lossArt, 94)}
 ${outcome(run.pass, message)}`;
}

export function still() {
  return `<div class="lab-schedule-designer-body"><div class="lab-schedule-designer-chart"><div data-picture role="status" aria-atomic="true">${picture(initial)}</div>
 ${(["warmup", "decay"] as const).map((key) => `<button type="button" disabled aria-label="${key} start control" style="left:${x(initial[key]) / 3.2}%;top:${y(initial.peak)}px"></button>`).join("")}</div>
 <div class="lab-schedule-designer-actions" data-plot-controls>${stillSegments("Decay shape", ["Cosine", "Linear"], "Cosine")}<button type="button" data-plot-action disabled>Reset</button></div>
 </div>`;
}
