import { gauge } from "../kit/gauge";
import { gpus, initial, serve } from "./model";

function chip(i: number, split: number) {
  const x = i * 80 + 40;
  const left = i < split;
  const ink = left ? "var(--silk)" : "var(--copper)";
  const pins = Array.from({ length: 6 }, (_, n) => `M${-20 + 8 * n} 29v12m0-68v-12`).join("");
  const cores = [-16, 2].flatMap((x) =>
    [-16, 2].map((y) => `<rect x="${x}" y="${y}" width="14" height="14" rx="2"/>`),
  );
  return `<g transform="translate(${x} 56)">
 <path d="M0 40V108H${(left ? 24 : 616) - x}" stroke="${ink}" stroke-width="3" fill="none"/>
 <path d="${pins}" stroke="var(--copper)" stroke-width="4"/>
 <rect x="-30" y="-24" width="60" height="60" rx="9" opacity=".35" fill="${ink}"/>
 <rect x="-30" y="-30" width="60" height="60" rx="9" fill="${ink}"/>
 <g fill="var(--mask-raised)">${cores.join("")}</g><circle cx="-21" cy="-21" r="2.5" fill="var(--mask-raised)"/></g>`;
}

export function draw(state: typeof initial) {
  const { prefill } = state;
  const q = serve(state);
  const chips = Array.from({ length: gpus }, (_, i) => chip(i, prefill));
  const capacity = q.capacity.toFixed(1);
  const blocked = q.wait > 0.01;
  return (
    `<div class="lab-split-serving-labels"><b>Prefill × ${prefill}</b><b>Decode × ${q.decode}</b></div>
 <div class="lab-split-serving-rack">
 <svg viewBox="0 0 640 240" width="100%" role="img" aria-label="${prefill} GPUs process prompts. ${q.decode} GPUs generate replies. Each request moves 512 MiB.">
 ${chips.join("")}
 <path d="M24 164v38q0 12 12 12H604q12 0 12-12V164" fill="none" stroke="var(--copper)" stroke-width="4"/>
 <path d="M600 180l16-17 16 17" stroke="var(--silk)" fill="none" stroke-width="4"/>
 <g transform="translate(${prefill * 80} 121)" fill="var(--silk)" stroke="var(--mask-raised)" stroke-width="4"><circle r="32"/><path d="M-13 0h26 M-7-7l-7 7 7 7 M7-7l7 7-7 7" fill="none" stroke-width="3"/></g>
 ${[0, 1, 2, 3].map((i) => `<rect data-packet transform="translate(${55 + i * 145} 214)" x="-16" y="-11" width="32" height="22" rx="4" fill="var(--silk)" stroke="var(--mask-raised)" stroke-width="3"/>`).join("")}
 </svg></div>
 <div class="lab-split-serving-labels"><span>120 ms/request</span><span>200 ms/request</span></div>` +
    gauge(
      [
        ["Capacity", `${capacity}/s`],
        ["KV transfer", `${q.transferMs.toFixed(1)} ms`],
        ["Last reply", `${Math.round(q.latency)} ms`],
      ],
      blocked
        ? `${q.bottleneck} limits the run. Request 40 waits ${Math.round(q.wait)} ms in queues.`
        : "All 40 requests arrive 50 ms apart. No request has to wait.",
      !blocked && q.latency < 400,
    )
  );
}
export function still() {
  return (
    `<div>${draw(initial)}</div>` +
    "<p>At 16 GB/s each request moves 512 MiB in 33.6 ms. Move one GPU to prefill to clear the queue.</p>"
  );
}
