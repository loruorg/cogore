import { outcome, plot } from "../kit/plot";
import { meetsGoal, mix } from "./model";

export function picture(left: number, right: number) {
  const sources = mix(left, right);
  let start = 0;
  const ribbons = sources
    .map(({ tokens }, i) => {
      const a = start,
        b = start + tokens * 3.2;
      start = b;
      const c = ((i + 0.5) * 320) / 3;
      const half = (b - a) * 0.2;
      return `<path d="M${a} 0 H${b} V24 C${b} 90 ${c + half} 72 ${c + half} 145 H${c - half} C${c - half} 72 ${a} 90 ${a} 24Z" fill="var(--silk)" opacity="${[0.26, 0.52, 0.93][i]}"/>
 <path data-flow d="M${(a + b) / 2} 26 C${(a + b) / 2} 90 ${c} 72 ${c} 145" stroke="var(${i === 2 ? "--mask" : "--silk"})" stroke-width="2" stroke-dasharray="2 10" stroke-linecap="round"/>`;
    })
    .join("");
  const totals = sources
    .map(
      ({ name, size, tokens, epochs }) =>
        `<div><b>${name}</b><strong>${tokens}B</strong><span>of ${size}B</span><div data-over="${epochs > 2}">${epochs > 2 ? "! " : ""}${epochs.toFixed(2)}×</div></div>`,
    )
    .join("");
  const over = sources.find((s) => s.epochs > 2);
  return `${plot("Each ribbon sends a share of 100 billion tokens to one source.", ribbons, 145)}
 <div class="lab-data-mixture-totals">${totals}</div>
 ${outcome(meetsGoal(sources), meetsGoal(sources) ? "Goal met. No source needs a third pass." : over ? `${over.name} needs more than two passes. Reduce its share.` : "Code has less than 20 billion tokens.")}`;
}
export function still() {
  return `<div class="lab-data-mixture-body"><p>Split 100 billion tokens.</p>
 <div class="lab-data-mixture-flow">
 <div data-picture role="status" aria-atomic="true">${picture(45, 65)}</div>
 <button type="button" disabled style="left:45%" aria-label="Web share">↔</button>
 <button type="button" disabled style="left:65%" aria-label="Code share">↔</button></div>
 <div class="lab-data-mixture-foot"><button type="button" data-plot-action disabled>Reset</button></div></div>`;
}
