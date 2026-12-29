import { choice, print, range } from "../decode-balance/panel";
import { box, dock, forklift, hot, ink, pallet, worker } from "./dock";
import { suppress } from "./model";
export const panel = {
  id: "suppress-boxes",
  labels: ["Worker IoU", "Boxes kept", "Duplicates"],
  dials: [
    range("Spacing", 20, 18, 78, (n) => `${n} px`),
    range("IoU limit", 0.3, 0.1, 0.95, (n) => n.toFixed(2), 0.05),
    range("Score limit", 0.7, 0.5, 0.95, (n) => n.toFixed(2), 0.01),
    choice("Compare", ["By class", "All"]),
  ],
  actions: ["Reset"],
  note: "A higher score wins. A dashed box lost because its overlap was above the limit.",
};
export function picture(gap: number, limit: number, perClass: boolean, minScore = 0.7) {
  const a = suppress(gap, limit, perClass, minScore);
  const boxes = a.candidates
    .map((b, i) => {
      const kept = a.kept.includes(b);
      if (b.score < minScore || (i === 3 && !kept)) return "";
      return box(b.x, b.y, b.w, b.h, kept && i !== 3 ? ink : hot, !kept);
    })
    .join("");
  const label = a.lost
    ? "One worker lost a box."
    : a.duplicate
      ? "Two boxes mark the same person."
      : "Two workers and a forklift have one box each.";
  const art = `${dock(
    label,
    `${pallet(50, 37, 0.95)}${pallet(310, 40, 0.85)}${pallet(318, 160)}${forklift(224, 99)}
 ${worker(120, 99, 1.12, 72)}${worker(120 + gap, 99, 1.12, 95)}
 ${boxes}<path d="M${102 + gap} 136h36m-6-6 6 6-6 6m-24-12-6 6 6 6" fill="none" stroke="${ink}" stroke-width="2"/>`,
  )}<div data-caption><span>Workers 0.96, 0.88</span><span>Lift 0.92 · Copy 0.76</span></div>`;
  return {
    art,
    values: [a.overlap.toFixed(2), `${a.kept.length} / 4`, String(Number(a.duplicate))],
    pass: !a.lost && !a.duplicate,
    hint:
      minScore > 0.88
        ? "The score limit removes a worker before the overlap test."
        : a.lost
          ? a.overlap > limit
            ? "The workers overlap. Raise the limit or move them apart."
            : "The lift hides a worker box. Compare by class."
          : a.duplicate
            ? "Two boxes mark one person. Lower the limit."
            : "Three objects, three boxes. Only the duplicate is gone.",
  };
}
export const still = () => print(panel, picture(20, 0.3, true));
