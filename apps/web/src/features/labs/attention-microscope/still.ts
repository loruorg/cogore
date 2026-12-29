import { attend, keys, start } from "./model";
export function plane(q: typeof start) {
  const x = 125 + 42 * q.x,
    y = 125 - 42 * q.y;
  const lines = keys
    .map(
      (
        k,
      ) => `<line x1="125" y1="125" x2="${125 + k.x * 42}" y2="${125 - k.y * 42}" stroke="var(--silk-muted)" stroke-width="2"/>
 <text x="${125 + k.x * 56}" y="${130 - k.y * 56}" text-anchor="middle" fill="currentColor" font-size="16">${k.name}</text>`,
    )
    .join("");
  return `<svg viewBox="0 0 250 250" aria-hidden="true">
 ${Array.from({ length: 5 }, (_, i) => `<path d="M${41 + i * 42} 12v226 M12 ${41 + i * 42}h226" fill="none" stroke="currentColor" opacity="${i === 2 ? 0.26 : 0.08}"/>`).join("")}
 ${lines}<line x1="125" y1="125" x2="${x}" y2="${y}" stroke="currentColor" stroke-width="4"/>
 <circle cx="${x}" cy="${y}" r="16" fill="var(--silk)"/><text x="${x}" y="${y + 5}" font-size="16" fill="var(--mask)" text-anchor="middle">Q</text></svg>`;
}
export function table(q: typeof start) {
  const { rows, output } = attend(q);
  return `<div class="lab-attention-microscope-table"><small>Key</small><small>Score</small><small>Weight</small><small>Value</small>
 ${rows.map((k) => `<span>${k.name} (${k.x}, ${k.y})</span><b>${k.score.toFixed(2)}</b><span><b>${(k.weight * 100).toFixed(1)}%</b><i style="transform:scaleX(${k.weight})"></i></span><b>${k.value}</b>`).join("")}</div>
 <div class="lab-readouts"><dl><div><dt>Query</dt><dd>(${q.x.toFixed(1)}, ${q.y.toFixed(1)})</dd></div><div><dt>Output</dt><dd>${output.toFixed(2)}</dd></div></dl></div>
 <p data-lab-solved="${(rows[1]?.weight ?? 0) >= 0.8}" data-state="${(rows[1]?.weight ?? 0) >= 0.8 ? "good" : ""}">${(rows[1]?.weight ?? 0) >= 0.8 ? "✓ B gets at least 80%." : "Move Q toward B."}</p>`;
}
export const caption = "The score is the dot product divided by the scale.";
export const still = () =>
  `<div class="lab-attention-microscope-scene"><div class="lab-attention-microscope-pair"><div class="lab-attention-microscope-plane">${plane(start)}</div><div class="lab-attention-microscope-output">${table(start)}</div></div><p>Scale √2 · ${caption}</p></div>`;
