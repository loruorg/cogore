import { outcome } from "../kit/plot";
import { capacity, documents, pack } from "./model";

const name = (id: number) => "ABCD"[id];
const tones = [
  "var(--silk)",
  "var(--silk-muted)",
  "color-mix(in srgb,var(--silk) 65%,var(--mask))",
  "var(--pad)",
];

export function picture(order: number[], isolate: boolean, first = -1) {
  const { rows, masks, padding, leaks } = pack(order, isolate);
  const diagram = rows
    .map((row, i) => {
      const cells = Array.from({ length: capacity }, (_, j) => {
        const id = row[j];
        return id === undefined ? "<span></span>" : `<b style="--doc:${tones[id]}">${name(id)}</b>`;
      }).join("");
      const mask = masks[i]
        ?.flatMap((line, y) =>
          line.map((v, x) =>
            v
              ? `<rect x="${x * 8}" y="${y * 8}" width="6.5" height="6.5" fill="${v === 2 ? "var(--hot)" : "var(--silk)"}"/>`
              : "",
          ),
        )
        .join("");
      return `<div class="lab-packing-rows-row"><div>${cells}</div><svg aria-hidden="true" viewBox="0 0 64 64">${mask}</svg></div>`;
    })
    .join("");
  return `<div class="lab-packing-rows-rows" aria-hidden="true">${diagram}</div>
 <div class="lab-packing-rows-counts"><b>${padding} pad tokens</b> · ${leaks} cross-document links</div>${outcome(!padding && !leaks, first >= 0 ? "Select a second document to swap." : padding ? "Match lengths that add up to eight." : leaks ? "Full rows. The mask still lets one document read another." : "Goal met. Both rows are full and isolated.")}`;
}
export function still() {
  const order = documents.map((_, i) => i);
  return `<div class="lab-packing-rows-body">
 <div class="lab-packing-rows-caption">Read order <span>Length in tokens</span></div>
 <div class="lab-packing-rows-deck">${order.map((id) => `<button type="button" data-sound="land" disabled><b>${name(id)}</b> ${documents[id]}</button>`).join("")}</div>
 <div class="lab-packing-rows-caption">Rows of 8 tokens <span>Causal mask</span></div>
 <div data-picture role="status" aria-atomic="true">${picture(order, false)}</div>
 <div class="lab-packing-rows-actions"><label class="lab-toggle"><input type="checkbox" role="switch" disabled><span>Isolate documents</span></label><button type="button" data-plot-action disabled>Reset</button></div></div>`;
}
