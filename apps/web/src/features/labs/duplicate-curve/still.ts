import { percent } from "../kit/format";
import { outcome, stillSegments } from "../kit/plot";
import { bands, documents, probability, scores, source } from "./model";

export function picture(b: number) {
  const points = scores.map((score) => probability(score, b));
  const pass = (points[0] ?? 0) >= 0.9 && (points[1] ?? 1) < 0.1;
  const strips = Array.from({ length: b }, () => `<span>${"<i></i>".repeat(32 / b)}</span>`).join(
    "",
  );
  const rows = documents
    .map((doc, i) => {
      const chance = points[i] ?? 0;
      const ok = i ? chance < 0.1 : chance >= 0.9;
      const value =
        chance < 0.0005 ? "&lt;0.1%" : chance > 0.9995 ? "&gt;99.9%" : percent(chance, 1);
      return `<div data-pair><div data-head><b>${i ? "Distant" : "Close"} · ${percent(scores[i] ?? 0)} overlap</b><strong data-ok="${ok}">${ok ? "✓" : "×"} ${value}</strong></div>
 <div data-track><i style="transform:scaleX(${chance})"></i><b style="left:${i ? 10 : 90}%"></b></div>
 <span>${doc
   .split(" ")
   .map((w) => (source.split(" ").includes(w) ? w : `<b>${w}</b>`))
   .join(" ")}</span></div>`;
    })
    .join("");
  return `<div data-head><b>${b} ${b === 1 ? "band" : "bands"} × ${32 / b} ${b === 32 ? "row" : "rows"}</b><span>32 hashes</span></div><div data-bands aria-hidden="true">${strips}</div>
 <p>One full band must match. Compare each line with this one.</p><p><b>${source}</b></p>${rows}
 ${outcome(pass, pass ? "Both rates meet the limits. More bands also catch more distant pairs." : (points[0] ?? 0) < 0.9 ? "Too many misses. Use more bands." : "Too many false matches. Use fewer bands.")}`;
}
export const still = () =>
  `<div class="lab-duplicate-curve-body"><div data-picture role="status" aria-atomic="true">${picture(4)}</div><div data-plot-controls>${stillSegments("Bands", bands.map(String), "4")}</div></div>`;
