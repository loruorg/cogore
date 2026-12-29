import { experts, type Router, route, start } from "./model";
export function paths(state: Router, selected: number) {
  const { tokens } = route(state);
  return `<svg viewBox="0 0 480 115" preserveAspectRatio="none" aria-hidden="true">${tokens
    .map(({ expert, dropped }, i) => {
      const x = i * 40 + 20,
        y = expert * 120 + 60;
      return `<path d="M${x} 14C${x} 62 ${y} 65 ${y} 114" fill="none" stroke="${dropped ? "var(--hot)" : "currentColor"}" stroke-width="${i === selected ? 4 : 2}" opacity="${i === selected || dropped ? 1 : 0.34}" ${dropped ? 'stroke-dasharray="6 4"' : ""}/><circle cx="${x}" cy="10" r="${i === selected ? 8 : 5}" fill="currentColor"/>`;
    })
    .join("")}</svg>`;
}
export function stack(state: Router, index: number, active: number) {
  const { tokens, capacity, counts } = route(state);
  return `<span>${experts[index]} · ${counts[index]}/${capacity}</span>${Array.from(
    { length: 6 },
    (_, slot) => {
      if (slot === 5 && (counts[index] ?? 0) > 6)
        return `<i data-state="bad">+${(counts[index] ?? 0) - 5}</i>`;
      const id = tokens.findIndex((t) => t.expert === index && t.slot === slot);
      return `<i data-slot="${slot < capacity ? "slot" : "extra"}" ${id >= 0 ? `data-id="${id}"` : ""} ${id >= 0 && slot >= capacity ? 'data-state="bad"' : ""} ${id >= 0 && id === active ? "data-active" : ""}>${id < 0 ? "" : `${slot >= capacity ? "× " : ""}${id + 1}`}</i>`;
    },
  ).join("")}`;
}
export function result(state: Router, active: number) {
  const { tokens, capacity, lost } = route(state);
  const t = tokens[active];
  return `<div data-lab-solved="${lost === 0 && capacity === 3}" class="lab-readouts"><dl><div><dt>Dropped</dt><dd data-state="${lost ? "bad" : "good"}">${lost ? "×" : "✓"} ${lost}</dd></div><div><dt>Slots</dt><dd data-state="${capacity > 3 ? "bad" : ""}">${capacity > 3 ? "× " : ""}${capacity * 4}</dd></div><div><dt>Expert</dt><dd>${experts[t?.expert ?? 0]}</dd></div></dl></div>
 <small>Token ${active + 1} to ${experts[t?.expert ?? 0]}${t?.dropped ? " ×" : ""} · ${t?.scores.map((v, i) => `${experts[i]} ${v.toFixed(2)}`).join(" · ")}</small>`;
}
export const still = () => {
  const state = start();
  return `<div class="lab-expert-router-scene"><div>${paths(state, 3)}<div class="lab-expert-router-grid">${experts.map((_, i) => `<div>${stack(state, i, 3)}</div>`).join("")}</div></div><div>${result(state, 3)}</div><p>Decrease A by 0.15 and increase the other three by 0.15. All 12 tokens fit.</p></div>`;
};
