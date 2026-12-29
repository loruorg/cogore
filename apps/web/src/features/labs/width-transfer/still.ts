import { outcome, stillSegments } from "../kit/plot";
import { rates, target, trial, widths } from "./model";
export const units = (v: number) => (v >= 1 ? String(v) : `1/${Math.round(1 / v)}`);
export const labels = rates.map(units);
export const modes = ["Standard", "μP scaling"];

export function layer(width: number, rate: number, mup: boolean) {
  const { local, change } = trial(width, rate / 1000, mup);
  const offset = Math.log2(change / target);
  return `<b>${width.toLocaleString("en-US")}</b><span>${units(local * 1000)}</span>
 <span data-track aria-hidden="true"><i data-sum data-hit="${change === target}" style="left:${50 + offset * 9}%">${change === target ? "✓" : ""}</i></span>
 <strong>${change.toFixed(3)}</strong>`;
}
export function result(rate: number, mup: boolean) {
  const pass = widths.every((w) => trial(w, rate / 1000, mup).change === target);
  return outcome(
    pass,
    pass
      ? "All five outputs agree. Wider layers use smaller weight steps."
      : mup
        ? "Steps now scale with width. Tap a width to tune the base rate."
        : "Tap a width to tune it. With a fixed step, twice the width gives twice the output change.",
  );
}
export function still() {
  return `<div class="lab-width-transfer-body">
 <div class="lab-width-transfer-key"><b>Width</b><span>Step*</span><span>Target · 0.256</span><span>Output</span></div>
 <div class="lab-width-transfer-layers">${widths.map((w) => `<button type="button" disabled aria-label="Tune width ${w}">${layer(w, 0.5, false)}</button>`).join("")}</div>
 <small>* Step × 0.001 · Each mark doubles the output.</small>
 <div data-picture role="status">${result(0.5, false)}</div>
 <div data-plot-controls>${stillSegments("Base rate × 0.001", labels, "1/2")}${stillSegments("Update rule", modes, "Standard")}</div></div>`;
}
