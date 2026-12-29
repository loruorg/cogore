import { budget, choices, type Entry, hours, incidents, order, samples, seed } from "./model";

export function chart(data: ReturnType<typeof samples>) {
  const high = Math.max(...data.map((point) => point.loss));
  const low = Math.min(...data.map((point) => point.loss));
  const maxNorm = Math.max(...data.map((point) => point.norm));
  const frames = data.map((point) => ({
    loss: 6 + (116 * (high - point.loss)) / (high - low),
    norm: 28 - (24 * point.norm) / maxNorm,
    rate: 28 - (24 * point.rate) / 2.56e6,
  }));
  return { high, low, frames };
}
function spark(data: ReturnType<typeof samples>, key: "norm" | "rate", index: number) {
  const { frames } = chart(data);
  const height = (i: number) => frames[i]?.[key] ?? 0;
  const path = data.map((_, i) => `${i * 2},${height(i).toFixed(1)}`).join(" ");
  return `<svg viewBox="0 0 126 32" preserveAspectRatio="none" aria-hidden="true"><polyline points="${path}" stroke="var(--silk-muted)" fill="none" stroke-width="1.5" vector-effect="non-scaling-stroke"/><circle fill="currentColor" cx="${index * 2}" cy="${height(index)}" r="3"/></svg>`;
}
function meter(data: ReturnType<typeof samples>, index: number) {
  const point = data[index] ?? data[0];
  if (!point) return "";
  const nodes = Array.from(
    { length: 128 },
    (_, i) => `<i ${i + 1 === point.node ? 'data-state="bad"' : ""}></i>`,
  ).join("");
  return `<div><dt>Gradient norm</dt><dd data-norm>${point.norm.toFixed(3)}</dd>${spark(data, "norm", index)}</div>
 <div><dt>Tokens/s</dt><dd data-rate>${(point.rate / 1e6).toFixed(2)}M</dd>${spark(data, "rate", index)}</div>
 <div><dt data-health>${point.node ? `Check node ${point.node}` : "128 nodes OK"}</dt><dd class="lab-run-console-nodes" aria-hidden="true">${nodes}</dd></div>`;
}
export function screen(key: number, entries: Entry[], live: boolean) {
  const round = entries.length;
  const bill = hours(entries.reduce((sum, f) => sum + f.minutes, 0));
  const alert = order(key)[round];
  if (!alert) {
    const correct = entries.filter((e) => e.fix).length;
    const worst = entries.find((e) => !e.fix);
    return `<div class="lab-run-console-scene"><strong data-lab-solved="${bill < budget}" data-state="${bill < budget ? "good" : "bad"}">${bill < budget ? "✓ Run complete" : "× Over budget"}</strong>
 <p>${correct} of 6 fixed on the first try. Recovery took <b>${bill} GPU h</b>. Costs are rounded.</p>
 <div class="lab-run-console-ledger">${entries.map((e) => `<div><span data-state="${e.fix ? "good" : "bad"}">${e.fix ? "✓" : "×"}</span><span>${e.name}<small>${e.action}</small></span><b>${hours(e.minutes)} h</b></div>`).join("")}</div>
 <p>${worst ? `${worst.why}` : "Save the loader state at each checkpoint."}</p>
 <div class="lab-run-console-options"><button type="button" data-replay>Replay</button><button type="button" data-next>New run</button></div></div>`;
  }
  const data = samples(key, round, alert);
  const last = data[63];
  const prior = entries.at(-1);
  const { high, low, frames } = chart(data);
  const path = frames.map((d, i) => `${10 * i},${d.loss.toFixed(2)}`).join(" ");
  return `<div class="lab-run-console-scene">
 <div class="lab-run-console-row"><strong>Alert ${round + 1} of ${incidents.length}</strong><span>${bill} / 1,000 GPU h</span></div>
 <div><div class="lab-run-console-row"><div class="lab-readouts"><dl><div><dt>Loss in nats</dt><dd data-loss>${last?.loss.toFixed(3)}</dd></div><div><dt>Step</dt><dd data-step>${last?.step}</dd></div></dl></div></div>
 <div class="lab-run-console-trace"><svg viewBox="0 0 630 128" preserveAspectRatio="none" aria-hidden="true">
 <rect x="475" y="0" width="155" height="128" fill="var(--hot)" opacity=".09"/>
 <polyline points="${path}" stroke="currentColor" stroke-width="2" fill="none" vector-effect="non-scaling-stroke"/>
 <polyline points="${path.split(" ").slice(48).join(" ")}" stroke="var(--hot)" stroke-width="2.5" fill="none" vector-effect="non-scaling-stroke"/></svg>
 <i style="--cursor-y:${(100 * (frames[63]?.loss ?? 0)) / 128}%"></i>${live ? '<input type="range" aria-label="Inspect training step" min="0" max="63" value="63">' : ""}</div>
 <div class="lab-run-console-row"><small>${data[0]?.step} to ${last?.step}</small><small>Loss ${low.toFixed(2)} to ${high.toFixed(2)}</small></div></div>
 <div class="lab-readouts"><dl class="lab-run-console-meter">${meter(data, 63)}</dl></div>
 <div class="lab-run-console-log"><small>Run log · ${prior ? `${prior.action} +${hours(prior.minutes)} GPU h` : "24B active · Sample loss"}</small>
 ${prior ? `<p><span data-state="${prior.fix ? "good" : "bad"}">${prior.fix ? "✓ Fixed." : "× Forced repair."}</span> ${prior.why}</p>` : `<p>${data[47]?.step} · Checkpoint saved. ${alert.name === "Repeated shard" ? "The next batch should use shard 20." : "All 128 nodes passed the last check."}</p>`}
 <p><span data-state="bad">▲ ${last?.step}</span> ${alert.log}</p></div>
 ${
   live
     ? `<div class="lab-run-console-options">${choices(alert, key, round)
         .map(
           (c, i) =>
             `<button type="button" data-pick="${i}">${c.name}<small>${hours(c.minutes)} GPU h</small></button>`,
         )
         .join("")}</div>
 <small>Missed fault = 15 min plus repair time.</small>`
     : `<p>${alert.name}. ${alert.why}</p><p>This repair takes ${alert.minutes} minutes on 1,024 GPUs. That costs ${hours(alert.minutes)} GPU hours.</p>`
 }
 </div>`;
}
export const still = () => screen(seed, [], false);
