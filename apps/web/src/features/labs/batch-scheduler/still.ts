import { percent } from "../kit/format";
import { gauge } from "../kit/gauge";
import { initial, jobs, schedule } from "./model";

export const columns = 20;
export function draw(length: number) {
  const plans = [schedule(jobs(length), false), schedule(jobs(length), true)] as const;
  function grid(flow: boolean) {
    const plan = flow ? plans[1] : plans[0];
    const rows = plan.runs.map((job) => {
      const name = String.fromCharCode(65 + job.id);
      return `<span data-travel="${flow}-${job.id}" style="grid-column:${job.start + 1}/${job.end + 1};grid-row:${job.slot + 1}" data-first="${job.id === 0}">${name}</span>`;
    });
    const hatch = Array.from({ length: 90 }, (_, i) => `M${i * 8} 0l-60 96`).join("");
    return `<div class="lab-batch-scheduler-key"><b>${flow ? "Continuous" : "Static"}</b><span>${plan.steps} steps · ${percent(plan.usage, 1)} busy</span></div>
   <div class="lab-batch-scheduler-lanes" role="img" aria-label="${plan.idle} empty slots over ${plan.steps} steps">
   <svg aria-hidden="true" preserveAspectRatio="none" viewBox="0 0 640 96" width="${(plan.steps / columns) * 100}%" height="96"><path d="${hatch}" stroke="var(--copper)" opacity=".52" stroke-width="2"/></svg>${rows.join("")}<i data-cursor></i></div>`;
  }
  const [fixed, flow] = plans;
  const diff = fixed.steps - flow.steps;
  return (
    `<div class="lab-batch-scheduler-plan">${grid(false)}${grid(true)}</div>` +
    gauge(
      [
        ["Job A", `${length} tokens`],
        ["Steps saved", String(diff)],
        ["Time saved", percent(diff / fixed.steps)],
      ],
      `Each stripe shows idle time. A free slot takes a new job on the next step.`,
      flow.usage > 0.85 && length === 10,
    )
  );
}
export function still() {
  return (
    `<div>${draw(initial)}</div>` +
    "<p>Each row is a slot. Each busy slot writes one token per step. All nine jobs are ready at the start.</p>"
  );
}
