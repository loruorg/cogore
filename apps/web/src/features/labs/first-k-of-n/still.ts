import { choice, print } from "../decode-balance/panel";
import { base, race } from "./model";
export const panel = {
  id: "first-k-of-n",
  labels: ["4th reply", "p99 read", "Read volume"],
  dials: [choice("Nodes to ask", ["4", "5", "6"])],
  actions: ["Reset"],
  note: "Each node stores one quarter of a coded prefix. A node has a 3% chance of a 24 ms delay. Tap to force the delay.",
};
export function picture(n: number, mask: number, live = false) {
  const { replies, fourth, p99 } = race(n, mask);
  const tracks = base
    .map((_, i) => {
      const time = replies[i];
      const slow = !!(mask & (1 << i)) && !!time;
      const accepted = !!time && time <= fourth;
      return `<button type="button" data-pick="${i}" ${live && time ? "" : "disabled"} aria-label="Node ${i + 1}, ${time ? `${time} ms` : "idle"}" aria-pressed="${slow}" data-used="${accepted}" data-idle="${!time}">
 <svg viewBox="0 0 34 32" fill="currentColor" aria-hidden="true">${[2, 12, 22].map((y) => `<rect x="1" y="${y}" width="32" height="8" rx="2"/><path d="M5 ${y + 4}h4m2 0h2" stroke="var(--mask-raised)" stroke-width="2"/>`).join("")}</svg>
 <span><i data-ms="${time ?? 0}" style="left:${(100 * (time ?? 0)) / 36}%"></i></span>
 <b>${time ? `${time} ms` : "Idle"}</b></button>`;
    })
    .join("");
  const art = `<div data-caption><b>Node replies</b><span>◆ First four</span></div><div class="lab-first-k-of-n-race" style="--finish:${(100 * fourth) / 36}%">${tracks}</div>`;
  return {
    art,
    values: [`${fourth} ms`, `${p99} ms`, `${n / 4}×`],
    pass: p99 <= 12,
    hint:
      fourth > 12
        ? "A late piece blocks recovery. Add a node or clear a delay."
        : p99 > 12
          ? "This read is fast. A delay can still block more than 1% of reads."
          : "Four pieces arrive on time in at least 99% of reads.",
  };
}
export const still = () => print(panel, picture(4, 0));
