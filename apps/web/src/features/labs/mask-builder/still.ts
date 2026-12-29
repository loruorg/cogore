import { causal, cells, inspect, reason, target, tokens } from "./model";
export function grid(mask: boolean[], live: boolean) {
  const tag = live ? "button" : "span";
  return `<div class="lab-mask-builder-grid"><small>Q / K</small>${tokens.map((label) => `<small>${label}</small>`).join("")}
 ${cells.map(({ q, k }, i) => `${k === 0 ? `<small>${tokens[q]}</small>` : ""}<${tag} ${live ? 'type="button"' : ""} data-cell="${i}" data-state="${mask[i] === target[i] ? "" : "bad"}">${symbol(mask, i)}</${tag}>`).join("")}</div>`;
}
export function symbol(mask: boolean[], i: number) {
  return mask[i] ? (target[i] ? "●" : "×") : target[i] ? "+" : "·";
}
export function label(mask: boolean[], i: number) {
  const cell = cells[i];
  if (!cell) return "";
  return `${tokens[cell.q]} to ${tokens[cell.k]} · ${reason(cell.q, cell.k)} · ${mask[i] ? "Open" : "Blocked"}`;
}
export function status(mask: boolean[], i: number) {
  const q = cells[i]?.q ?? 0;
  const { errors, share, seen } = inspect(mask, q);
  const output =
    q === 4
      ? "Discard the padding query."
      : seen
        ? `${(100 * share).toFixed(0)}% leak at equal scores.`
        : "No keys. Softmax is undefined.";
  return `<div data-lab-solved="${errors === 0}" class="lab-readouts"><dl><div><dt>Cells to fix</dt><dd data-state="${errors ? "bad" : "good"}">${errors ? `× ${errors}` : "✓ 0"}</dd></div><div><dt>Open keys</dt><dd>${seen}</dd></div></dl></div><p>${label(mask, i)}</p><small>${output}</small>`;
}
export const legend = "● Open   · Blocked   × Leak   + Missing";
export const still = () =>
  `<div class="lab-mask-builder-scene"><small>${legend}</small>${grid(causal, false)}<div class="lab-mask-builder-report">${status(causal, 10)}</div><p>Block both A keys for both B queries. Discard the padding row.</p></div>`;
