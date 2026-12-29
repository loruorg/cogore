import { outcome, plot } from "../kit/plot";
import { cost } from "./model";

function pan(x: number, y: number, weight: number) {
  // Each block is a quarter of one lower bound. Fill the last one proportionally.
  const load = Array.from({ length: Math.ceil(weight * 4) }, (_, i) => {
    const w = Math.min(1, weight * 4 - i);
    return `<rect x="${-39 + (i % 8) * 10}" y="${85 - Math.floor(i / 8) * 7}" width="${8 * w}" height="5" rx="1" fill="var(--silk)"/>`;
  }).join("");
  return `<g transform="translate(${x} ${y})">
 <path d="M0 0V6L-41 27L-49 92H49L41 27L0 6" stroke="var(--copper)" stroke-width="1.5"/>
 <path d="M-49 92Q0 119 49 92" fill="var(--silk)"/>
 ${load}</g>`;
}
export function picture(index: number) {
  const c = cost(index);
  const tilt = Math.log2(c.tokenFactor / c.stepFactor) * 7;
  const art = `<path d="M151 170L160 44L169 170Z" fill="var(--copper)"/><path d="M130 170H190" stroke="var(--silk)" stroke-width="4" stroke-linecap="round"/>
 <path data-beam d="M56 ${44 - tilt}L264 ${44 + tilt}" stroke="var(--silk)" stroke-width="5" stroke-linecap="round"/>
 <circle cx="160" cy="44" r="6" fill="var(--mask-raised)" stroke="var(--silk)" stroke-width="2"/>
 ${pan(56, 44 - tilt, c.stepFactor)}${pan(264, 44 + tilt, c.tokenFactor)}`;
  const ticks = Array.from(
    { length: 9 },
    (_, i) => `<i style="left:${((i + 0.5) * 100) / 9}%" data-active="${i === index}"></i>`,
  ).join("");
  const status = c.pass
    ? "Goal met. The critical batch is 256,000 tokens."
    : c.stepFactor > 2
      ? "Too many updates. Double the batch."
      : "Too many tokens. Halve the batch.";
  return `<div class="lab-noise-scale-labels"><div>Mean steps<b>${c.steps.toLocaleString("en-US", { maximumFractionDigits: 1 })}</b>${c.stepFactor}× 1,000</div>
 <div>Tokens<b>${c.tokens / 1e6}M</b>${c.tokenFactor}× 256M</div></div>
 ${plot("The scale compares steps and tokens relative to their lower bounds.", art, 188)}
 <div class="lab-noise-scale-track">${ticks}</div>
 <div class="lab-noise-scale-axis">16K <b>${c.batch.toLocaleString("en-US")} per batch</b> 4.096M</div>
 ${outcome(c.pass, status)}`;
}

export function still() {
  return `<div class="lab-noise-scale-body"><div data-picture role="status" aria-atomic="true">${picture(7)}</div>
 <input type="range" name="batch" min="0" max="8" value="7" aria-label="Tokens per batch" disabled>
 </div>`;
}
