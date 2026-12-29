import { type Plan, plan, start } from "./model";
export function calendar(input: Plan, live = false) {
  const p = plan(input);
  const tag = live ? "button" : "span";
  const cells = Array.from({ length: 28 }, (_, i) => {
    const share = Math.min(1, Math.max(p.days - i, 0));
    return `<${tag} ${live ? 'type="button"' : ""} data-day-end="${i + 1}" ${i >= 14 && share ? 'data-state="bad"' : ""}><i style="transform:scaleX(${share})"></i>${i + 1}</${tag}>`;
  }).join("");
  return `<div class="lab-readouts"><dl><div><dt>Finish</dt><dd>${p.days.toFixed(2)} days</dd></div><div><dt>Cost in USD</dt><dd>${Math.round(p.cost).toLocaleString("en-US")}</dd></div></dl></div>
 <div class="lab-run-planner-month" aria-label="First four weeks">${cells}</div>
 <p data-lab-solved="${p.pass}" data-state="${p.pass ? "good" : "bad"}">${p.days > 14 ? "× Late" : p.pass ? "✓ On time" : "× Over budget"} · ${p.gpus} GPUs · Save every ${p.interval} min</p>
 <small>Job MTBF ${(p.mtbf / 60).toFixed(1)} h · Save 2 min · Restart 5 min</small>`;
}
export const terms = "Each GPU supplies 1 PFLOP/s at USD 2 per hour.";
export const still = () =>
  `<div class="lab-run-planner-scene">${calendar(start)}<p>At 45% use, 1.4 trillion tokens take more than two weeks. Each GPU runs for 4 years on average between failures.</p><p>With 1,536 GPUs, the run takes ${plan({ ...start, racks: 6 }).days.toFixed(2)} days. More GPUs increase the failure rate.</p><small>${terms}</small></div>`;
