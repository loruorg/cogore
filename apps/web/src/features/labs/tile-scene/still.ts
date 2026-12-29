import { choice, print, range } from "../decode-balance/panel";
import { box, dock, forklift, hot, ink, pallet, worker } from "../suppress-boxes/dock";
import { tile } from "./model";
export const panel = {
  id: "tile-scene",
  labels: ["People", "Duplicates", "Passes"],
  dials: [
    choice("Tile grid", ["Full", "2 × 1", "3 × 2", "4 × 2"], 1),
    range("Overlap", 0, 0, 216, (n) => `${n} px`, 12),
    choice("Boxes", ["Raw", "Merge"]),
  ],
  actions: ["Reset"],
  note: "Each pass fits a tile into 640 px. A person must fit inside it and span at least 44 px.",
};
export function picture(layout: number, overlap: number, merge: boolean) {
  const t = tile(layout, overlap, merge);
  const seams = Array.from({ length: t.cols - 1 }, (_, i) => (i + 1) * t.w);
  const stripe = (
    n: number,
    len: number,
  ) => `<rect x="${n - t.pad}" width="${2 * t.pad}" height="${len}" opacity=".18"/>
 <path d="M${n - t.pad} 0v${len}M${n + t.pad} 0v${len}" stroke="${ink}" stroke-width="1.5" stroke-dasharray="6 3"/>`;
  const cuts =
    seams.map((x) => stripe(x, 180)).join("") +
    (t.rows > 1
      ? `<g transform="rotate(90) translate(180 -360) scale(-1 1)">${stripe(90, 360)}</g>`
      : "");
  const labels = t.targets
    .map((p) => {
      const w = p.w + 10;
      return (
        worker(p.x, p.y, p.w / 26, 45) +
        (!p.hits
          ? `<circle cx="${p.x}" cy="${p.y}" r="${w / 2}" stroke="${hot}" stroke-dasharray="3 3" fill="none" stroke-width="2"/>`
          : box(p.x, p.y, w, w, ink) + (p.hits > 1 ? box(p.x, p.y, w + 7, w + 7, hot) : ""))
      );
    })
    .join("");
  const art =
    dock(
      `${t.found} workers found with ${t.duplicates} extra boxes`,
      pallet(44, 38, 0.7) +
        pallet(75, 38, 0.7) +
        pallet(314, 150, 0.8) +
        forklift(90, 91, 0.59) +
        forklift(272, 106, 0.59, 180) +
        cuts +
        labels,
    ) +
    `<div data-caption><span>2,160 × 1,080 px</span><span>Smallest · ${t.minPixels.toFixed(1)} px</span></div>`;
  const pass = t.found === 6 && t.duplicates === 0 && t.passes <= 6;
  return {
    art,
    values: [`${t.found} / 6`, String(t.duplicates), String(t.passes)],
    pass,
    hint:
      t.passes > 6
        ? "Eight passes exceed the budget. Try a smaller grid."
        : t.minPixels < 44
          ? layout < 2
            ? "Small people disappear. Use more tiles."
            : "Too much overlap shrinks each person. Reduce it."
          : t.found < 6
            ? "A seam cuts through a person. Increase the overlap."
            : t.duplicates
              ? "Two tiles see the same person. Merge their boxes."
              : "Six passes find all six people, with one box each.",
  };
}
export const still = () => print(panel, picture(1, 0, false));
