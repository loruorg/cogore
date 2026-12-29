import { outcome, plot, trace } from "../kit/plot";
import { fit, runs, target, truth } from "./model";
export const start = [true, true, true, false, false, false];
export const x = (c: number) => 22 + (280 * Math.log(c)) / Math.log(target);
export const y = (loss: number) => 22 + (140 * (3.5 - loss)) / 1.4;
export function picture(enabled: boolean[]) {
  const data = runs.filter((_, i) => enabled[i]);
  const result = fit(data);
  const future = result.predict(target);
  const edge = (key: "loss" | "high" | "low", back = false) =>
    trace(81, (i) => {
      const c = target ** (back ? 1 - i / 80 : i / 80);
      return [x(c), y(result.predict(c)[key])];
    });
  const last = data.at(-1)?.compute ?? 1;
  const art = `<path d="M${x(last)} 0V200" stroke="var(--silk-muted)" stroke-dasharray="3 4"/>
 <path d="${edge("high")}${edge("low", true).replace("M", "L")}Z" fill="var(--silk)" opacity=".15"/>
 <path d="${edge("loss")}" stroke="var(--silk)" stroke-width="2.2"/>
 <path d="M302 ${y(future.low)}V${y(future.high)}" stroke="var(--silk)" stroke-width="1.5"/>
 <path d="M297 ${y(truth(target))}h10m-5 -5v10" stroke="var(--silk)" stroke-width="2.5"/>`;
  const diff = future.loss - truth(target);
  return `<div>${plot("Power law and 95% band. The cross marks the true loss.", art, 200)}</div>
 <div class="lab-scaling-fit-axis"><span>1×</span>Compute · log scale<span>1,024×</span></div>
 <div class="lab-scaling-fit-result"><div>Exponent<b>${result.exponent.toFixed(3)}</b></div><div>Forecast<b>${future.loss.toFixed(3)}</b></div><div>95% band<b>${future.low.toFixed(2)} to ${future.high.toFixed(2)}</b></div></div>
 ${outcome(Math.abs(diff) < 0.05, `${Math.abs(diff) < 0.05 ? "Goal met." : "Try a wider range."} The fit is ${Math.abs(diff).toFixed(3)} nats too ${diff < 0 ? "low" : "high"}.`)}`;
}
export function still() {
  const dots = runs
    .map(
      ({ compute, loss }, i) =>
        `<button type="button" disabled title="${compute}× compute, loss ${loss.toFixed(3)}" aria-label="${compute} times compute, loss ${loss.toFixed(3)}" aria-pressed="${start[i]}" style="left:${x(compute) / 3.2}%;top:${y(loss)}px"></button>`,
    )
    .join("");
  return `<div class="lab-scaling-fit-body"><div class="lab-scaling-fit-key"><span>Floor 1.6 · 4% log noise</span> <span>+ True value ${truth(target).toFixed(3)}</span></div>
 <div class="lab-scaling-fit-chart"><div data-picture role="status" aria-atomic="true">${picture(start)}</div>${dots}</div>
 <div class="lab-scaling-fit-actions"><button type="button" data-plot-action disabled>Use all runs</button><button type="button" data-plot-action disabled>Reset</button></div>
 </div>`;
}
