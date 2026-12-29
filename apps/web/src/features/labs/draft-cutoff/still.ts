import { choice, print } from "../decode-balance/panel";
import { chances, curve } from "./model";
export const panel = {
  id: "draft-cutoff",
  labels: ["Mean kept", "Round cost", "Speedup"],
  dials: [choice("Server load", ["Light", "Heavy"], 1)],
  actions: ["Reset"],
  note: "Bar height shows the chance of keeping the full prefix. Each round adds one correction or bonus token.",
};
export function picture(cut: number, busy: boolean, live = false) {
  const rows = curve(busy);
  const best = Math.max(...rows.map((r) => r.rate));
  const row = rows[cut] ?? rows[0];
  if (!row) throw Error("Missing cost");
  const buttons = rows
    .map(
      (
        r,
        i,
      ) => `<button data-pick="${i}" aria-label="Verify ${i} draft tokens" type="button" ${live ? "" : "disabled"} aria-pressed="${cut === i}" data-kept="${i <= cut}">
 ${i ? `${Math.round(100 * (chances[i - 1] ?? 0))}%` : "Base"}
 <span style="height:${r.reach * 85}px"></span><b>${i}</b></button>`,
    )
    .join("");
  const points = rows.map((r, i) => [i * 40 + 20, 74 - (r.cost * 64) / 30]);
  const art = `<div data-caption><b>Chance if prior tokens pass</b><span>Cut at ${cut}</span></div>
 <div class="lab-draft-cutoff-draft">
 ${buttons}
 <i data-travel="cut" style="left:min(calc(100% - 6px),${((cut + 1) / 7) * 100}%)"></i></div>
 <div data-caption><span>Cost per round</span><b>${row.rate.toFixed(0)} tokens/s</b></div>
 <div class="lab-draft-cutoff-cost"><svg viewBox="0 0 280 84" height="84" preserveAspectRatio="none" aria-label="Round cost for zero to six drafts in milliseconds" role="img">
 <path d="M20 74H260" stroke="var(--copper)" stroke-dasharray="2 4"/>
 <polyline points="${points.join(" ")}" stroke="var(--silk)" stroke-width="2" fill="none"/>
 </svg>${points.map(([x, y], i) => `<i data-cut="${i === cut}" style="left:${(x ?? 0) / 2.8}%;top:${y}px"></i>`).join("")}</div>`;
  const pass = row.rate === best;
  return {
    art,
    values: [row.accepted.toFixed(2), `${row.cost.toFixed(1)} ms`, `${row.speed.toFixed(2)}×`],
    pass,
    hint: pass
      ? cut === 0
        ? "At light load, even one draft costs more time than it saves."
        : "Peak rate. The next token rarely survives the whole prefix."
      : `Try ${rows.findIndex((r) => r.rate === best) < cut ? "fewer" : "more"} drafts. The best rate is ${best.toFixed(0)} tokens/s.`,
  };
}
export const still = () => print(panel, picture(6, true));
