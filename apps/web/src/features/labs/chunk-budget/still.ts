import { gauge } from "../kit/gauge";
import { chunk, initial, prompt } from "./model";
export function draw(amount: number) {
  const q = chunk(amount);
  const row = Array.from({ length: 32 }, (_, i) => {
    const marker = (i + 1) % (amount / 64) === 0;
    return `<div style="margin-right:1px;${marker ? "box-shadow:inset -3px 0 var(--mask-raised)" : ""}" data-active="${i < amount / 64}"></div>`;
  });
  let elapsed = 0;
  const cuts = q.steps.map((step) => {
    const left = (elapsed / q.ttft) * 100;
    elapsed += step.ms;
    return `<span style="left:${left}%;width:${(step.ms / q.ttft) * 100}%"></span>`;
  });
  const note = q.pass
    ? "Both targets pass. Try the next larger cut."
    : q.gap >= 20
      ? "The current replies wait too long. Use a smaller chunk."
      : "Too many steps delay the first token. Use a larger chunk.";
  return (
    `<div class="lab-chunk-budget-line"><b>${amount} prompt tokens</b><span>+ 32 for decode</span></div>
 <div class="lab-chunk-budget-ruler" role="img" aria-label="First half of a ${prompt} token prompt. Each block holds 64 tokens.">${row.join("")}<i style="left:${(amount / 2048) * 100}%">↔</i></div>
 <div class="lab-chunk-budget-line"><span>First 2,048 of 4,096 tokens</span><span>${q.steps.length} steps</span></div>
 <div class="lab-chunk-budget-time" role="img" aria-label="Each gap is the time between two output tokens for an active reply.">${cuts.join("")}</div>
 <div class="lab-chunk-budget-line"><span>Start</span><span>First token</span></div>` +
    gauge(
      [
        ["Step budget", String(q.budget)],
        ["First token", `${q.ttft.toFixed(1)} ms`],
        ["Max gap", `${q.gap.toFixed(1)} ms`],
      ],
      note,
      q.pass,
    )
  );
}
export function still() {
  return (
    `<div>${draw(initial)}</div>` +
    "<p>A step takes 4 ms plus 32 μs per token. A 448-token chunk meets both targets.</p>"
  );
}
