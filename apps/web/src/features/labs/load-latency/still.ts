import { percent } from "../kit/format";
import { gauge } from "../kit/gauge";
import { capacity, initial, maxRate, queue } from "./model";

export function draw(rate: number) {
  const q = queue(rate);
  const cells = Array.from({ length: 12 }, (_, i) => {
    const x = 258 - i * 21;
    return `<rect x="${x}" y="47" width="17" height="30" rx="4" fill="var(--${!q.stable ? "hot" : i < q.mean ? "silk" : "mask-sunken"})"/>`;
  }).join("");
  const flow = q.stable
    ? `<circle data-job cx="266" cy="62" r="5" fill="var(--mask-raised)" stroke="var(--silk)" stroke-width="2"/><path d="M274 62H311m-9 -7 9 7-9 7" stroke="var(--silk)" stroke-width="3" fill="none"/>`
    : `<path d="M283 36l9 16-12 9 14 11-7 18" stroke="var(--hot)" stroke-width="5" fill="none"/>`;
  const count = q.stable ? q.mean.toFixed(1) : "∞";
  const note = !q.stable
    ? "Arrivals meet or exceed capacity. The queue grows without a limit."
    : q.goodput < 30
      ? rate > 40
        ? "The queue is too long. Reduce arrivals."
        : "The server has room. Increase arrivals."
      : "More arrivals can mean fewer replies on time.";
  const ms = (v: number) => (Number.isFinite(v) ? `${Math.round(v)} ms` : "∞");
  return (
    `<div class="lab-load-latency-key"><b>${rate} ${rate === 1 ? "request" : "requests"}/s</b><span>Capacity · ${capacity}/s</span></div>
 <div class="lab-load-latency-inlet"><div style="width:${(100 * (rate - 1)) / (maxRate - 1)}%"></div><b style="left:${(100 * (rate - 1)) / (maxRate - 1)}%">↔</b><span></span></div>
 <svg class="lab-load-latency-queue" viewBox="0 0 320 140" width="100%" role="img" aria-label="Mean number of requests in the system: ${count}. The line shows up to twelve.">
 <g fill="var(--silk)" font-size="15"><text x="5" y="25">Mean in system · ${count}</text><text x="315" text-anchor="end" y="25">${q.stable ? "Server" : "× Overload"}</text>
 ${cells}${flow}<text x="5" y="108">Within 200 ms</text><text x="315" y="108" text-anchor="end">${percent(q.onTime, 1)}</text></g>
 <rect x="5" y="118" width="310" height="16" rx="5" fill="var(--mask-sunken)"/><rect x="5" y="118" width="${310 * q.onTime}" height="16" rx="5" fill="var(--silk)"/>
 <circle data-travel="deadline" cx="${5 + 310 * q.onTime}" cy="126" r="5" fill="var(--silk)" stroke="var(--mask-raised)" stroke-width="2"/></svg>` +
    gauge(
      [
        ["Median", ms(q.p50)],
        ["p99", ms(q.p99)],
        ["Goodput", `${q.goodput.toFixed(1)}/s`],
      ],
      note,
      q.goodput >= 30,
    )
  );
}
export const still = () =>
  `<div>${draw(initial)}</div><p>At 40 requests/s, ${queue(40).goodput.toFixed(1)} finish each second within 200 ms.</p>`;
