import { percent } from "../kit/format";
import { gauge } from "../kit/gauge";
import { best, initial, maxDraft, targetMs, verify } from "./model";

export function draw(state: typeof initial) {
  const result = verify(state);
  const optimum = best(state);
  const branches = Array.from({ length: maxDraft }, (_, i) => {
    const x = 15 + 32 * i;
    const p = result.survival[i];
    const prev = result.survival[i - 1] ?? 1;
    if (p === undefined)
      return `<circle cx="${x}" cy="48" r="8" stroke="var(--silk-muted)" stroke-dasharray="3 3" fill="none"/>`;
    const lost = prev - p;
    const bend = 74 + lost * 84;
    return `<path d="M${x - 15} 48h30" stroke="var(--silk)" stroke-width="${2 + prev * 14}"/>
 <path d="M${x} 48v${bend - 48}" stroke="var(--hot)" stroke-width="${2 + lost * 14}"/>
 <path d="M${x - 4} ${bend - 4}l8 8m-8 0 8-8" stroke="var(--hot)" stroke-width="2.5"/>
 <circle cx="${x}" cy="48" r="10" stroke="var(--silk)" stroke-width="3" fill="var(--mask-raised)"/>
 <text x="${x}" y="23" fill="var(--silk)" text-anchor="middle" font-size="15">${i + 1}</text>`;
  }).join("");
  const speed = result.speed;
  return (
    `<div class="lab-speculation-key"><b>Draft · ${state.length} tokens</b><span>All pass · ${percent(result.survival.at(-1) ?? 0, 1)}</span></div>
 <svg class="lab-speculation-flow" viewBox="0 0 320 170" role="img" aria-label="Each branch shows the chance the first rejection occurs at that token.">
 ${branches}<g data-travel="cut" transform="translate(${state.length * 32 - 17} 48)"><circle r="14" fill="var(--silk)" stroke="var(--mask-raised)" stroke-width="2"/><path d="M-8 0H8 M-3 -5L-8 0 -3 5 M3 -5L8 0 3 5" fill="none" stroke="var(--mask-raised)" stroke-width="2"/></g></svg>
 <div class="lab-speculation-cost"><span>× First rejection</span><span>Round · ${result.cost.toFixed(1)} ms</span></div>` +
    gauge(
      [
        ["Speed", `${speed.toFixed(2)}×`],
        ["Tokens/round", result.tokens.toFixed(2)],
        ["Wasted/round", result.waste.toFixed(2)],
      ],
      speed > 2.5
        ? "Verification saves time even when some tokens fail."
        : state.length === optimum
          ? "This length is fastest. Increase acceptance or reduce draft time."
          : state.length > optimum
            ? "Each extra token costs time. Try a shorter draft."
            : "Lengthen the draft. Verification adds one target token.",
      speed > 2.5,
    )
  );
}
export const still = () =>
  `<div>${draw(initial)}</div><p>A normal step takes ${targetMs} ms. Each branch ends the draft at the first error.</p>`;
