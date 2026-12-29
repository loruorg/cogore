import { type Action, type Cause, hint, trace } from "./model";
export function picture(cause: Cause, action: Action, live = false) {
  const data = trace(cause, action),
    prior = trace(cause, "Do nothing");
  const last = data.at(-1);
  if (!last) return "";
  const won = last.norm < 0.05;
  const x = (step: number) => 14 + 24 * step;
  const y = (value: number) => 22 + (2 - Math.log10(Math.max(value, 0.0001))) * 29;
  const path = (points: typeof data) =>
    points.map((p, i) => `${i ? "L" : "M"}${x(p.step)} ${y(p.norm)}`).join("");
  const limit = y(0.05);
  const chart = `<svg viewBox="0 0 320 203" role="img" aria-label="Gradient norm on a log scale. The fault starts at step 5. The dashed line is the untreated run.">
 <path d="M14 ${limit}H302" stroke="var(--silk-muted)" stroke-dasharray="3 4" />
 <path d="M134 28V174" stroke="var(--copper)" stroke-dasharray="4 4"/>
 <path d="${path(prior)}" stroke="var(--hot)" stroke-width="2" stroke-dasharray="5 4" fill="none"/>
 <path d="${path(data)}" stroke="var(--silk)" stroke-width="3" stroke-linejoin="round" fill="none"/>
 <g fill="var(--silk)" font-size="14">${live ? "" : '<text x="134" y="15" text-anchor="middle">Fault</text>'}<text x="12" y="${limit - 6}">0.05</text><text x="12" y="198">Step 0</text><text x="134" y="198" text-anchor="middle">5</text><text x="306" y="198" text-anchor="end">12</text></g>
 ${data.map((p) => `<circle data-travel="${p.step}" cx="${x(p.step)}" cy="${y(p.norm)}" r="${p.step === 12 ? 7 : 4}" fill="var(--${p.step === 12 ? (won ? "ok" : "hot") : "silk"})" stroke="var(--mask-raised)" stroke-width="1.5"/>`).join("")}</svg>`;
  return `<div class="lab-readouts"><dl><div><dt>Gradient norm</dt><dd>${last.norm.toPrecision(3)}</dd></div><div><dt>Batch loss</dt><dd>${last.loss.toPrecision(3)}</dd></div></dl></div><div class="lab-loss-spike-chart">${live ? `<button type="button">${action} ↻</button>` : ""}${chart}</div>
 <small>Log scale · Dashes show the run without a repair.</small>
 <p data-lab-solved="${won}" data-state="${won ? "good" : "bad"}">${won ? "✓ Stable" : last.overflow ? "× Update blocked" : "× Outside limit"} · Rate ${last.rate} · Scale 2<sup>${Math.log2(last.scale)}</sup></p>`;
}
export const still = () =>
  `<div class="lab-loss-spike-scene"><div class="lab-loss-spike-output">${picture("Bad batch", "Skip batch")}</div><p>${hint["Bad batch"]}</p></div>`;
