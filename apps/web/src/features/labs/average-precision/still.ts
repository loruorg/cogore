import { choice, print, range } from "../decode-balance/panel";
import { percent } from "../kit/format";
import { box, dock, forklift, good, hot, ink, muted, pallet, worker } from "../suppress-boxes/dock";
import { evaluate, truth } from "./model";
export const panel = {
  id: "average-precision",
  labels: ["Precision", "Recall", "AP"],
  dials: [
    range("Score limit", 0.85, 0.35, 0.96, (n) => n.toFixed(2), 0.01),
    choice("Match IoU", ["0.50", "0.75"]),
  ],
  actions: ["Reset"],
  note: "Each person can match once. AP uses all scores. The dot shows the current score limit.",
};
export function picture(score: number, limit: number, live = false) {
  const { points, ap, found, falseAlarms, precision, recall } = evaluate(score, limit);
  const marks = points
    .map((p) => {
      const show = p.score >= score;
      const color = show ? (p.hit ? good : hot) : muted;
      return (
        box(p.x, p.y, p.w, p.h, color, !show) +
        (show
          ? `<path d="${p.hit ? "M-5 0l4 4 7-9" : "M-4-4l8 8m0-8-8 8"}" transform="translate(${p.x + 24} ${p.y - 13})" stroke="${color}" stroke-width="3" fill="none"/>`
          : "")
      );
    })
    .join("");
  const scene = dock(
    `${found} people matched, ${falseAlarms} false alarms`,
    pallet(113, 52) +
      pallet(320, 142) +
      forklift(196, 59, 0.72) +
      truth.map((b) => worker(b.x, b.y, 1.1, 30)).join("") +
      marks,
  );
  const picks = points
    .map(
      (p, i) =>
        `<button type="button" data-pick="${i}" aria-label="Set score limit to ${p.score}" ${live ? "" : "disabled"} style="left:${p.x / 3.6}%;top:${p.y / 1.8}%"><span>${p.score.toFixed(2)}</span></button>`,
    )
    .join("");
  const path = points
    .filter((p) => p.score >= score)
    .map((p) => `L${6 + p.recall * 288} ${88 - 80 * p.precision}`)
    .join("");
  const art = `<div class="lab-average-precision-pair"><div data-image>${scene}${picks}</div>
 <div><div data-caption><b>Precision</b><span>${found} hits · ${falseAlarms} false</span></div>
 <div data-curve><svg role="img" aria-label="Precision versus recall, both from zero to one" viewBox="0 0 300 96" preserveAspectRatio="none" height="96" fill="none">
 <path d="M6 8H294M6 48H294M78 8V88M150 8V88M222 8V88M294 8V88" stroke="${muted}" stroke-opacity=".6" stroke-dasharray="2 4"/>
 <path d="M6 8V88H294" stroke="${muted}"/>
 <path d="M6 8${path}" stroke="${ink}" stroke-width="3" stroke-linejoin="round"/></svg>
 <i data-travel="current" style="left:${2 + 96 * recall}%;top:${88 - 80 * precision}px"></i></div>
 <div data-caption><span>0</span><span>Recall</span><span>1</span></div></div></div>`;
  const pass = found === truth.length && falseAlarms <= 1;
  return {
    art,
    values: [percent(precision), percent(recall), ap.toFixed(3)],
    pass,
    hint: pass
      ? "All four match. The pallet adds one false alarm."
      : limit > 0.5
        ? "A box is too far from its label. Try the lower IoU."
        : found < 4
          ? "Some people have no match. Lower the score limit."
          : "Both pallets count as people. Raise the score limit.",
  };
}
export const still = () => print(panel, picture(0.85, 0.5));
