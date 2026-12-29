import { choice, print, range } from "../decode-balance/panel";
import { dock, forklift, hot, ink, pallet, worker } from "../suppress-boxes/dock";
import { detections, follow, last } from "./model";
export const panel = {
  id: "track-gap",
  labels: ["Matches", "ID switches", "Box score"],
  dials: [
    range("Frame", 18, 0, last),
    choice("Use boxes", ["Strong", "+ Weak"]),
    choice("Predict from", ["Last box", "Speed"]),
  ],
  actions: ["Run", "Reset"],
  note: "Strong boxes score at least 0.60. A second pass can use scores down to 0.20 for existing tracks.",
};
export function picture(frame: number, weak: boolean, motion: boolean) {
  const { tracks, switches, matched } = follow(frame, weak, motion);
  const current = detections(frame);
  const score = current[0]?.score ?? 0;
  const trail = tracks
    .map(
      (t) =>
        `<polyline points="${t.trail.map((p) => `${p.x},${p.y}`).join(" ")}" fill="none" stroke="${t.id === t.last.person ? ink : hot}" stroke-width="2.5" stroke-dasharray="${t.id === 1 ? "none" : "6 4"}"/>`,
    )
    .join("");
  const workers = current
    .filter((p) => p.score > 0)
    .map((p) => worker(p.x, p.y, 1, p.person === 1 ? 90 : -90))
    .join("");
  const tags = tracks
    .map((t) => {
      const lost = t.seen !== frame;
      const wrong = t.id !== t.last.person;
      return `<b data-wrong="${wrong}" style="left:${t.last.x / 3.6}%;top:${t.last.person === 1 ? 24 : 89}%">${wrong ? "× " : ""}ID ${t.id}${lost ? " ?" : ""}</b>`;
    })
    .join("");
  const art = `<div class="lab-track-gap-dock">${dock(`Frame ${frame}. ${matched} matched tracks, ${switches} ID switches.`, pallet(25, 39, 0.65) + pallet(335, 156, 0.65) + trail + workers + forklift(180, 99, 1.12, 90))}${tags}</div>
 <div data-caption><span>Worker 1 →</span><span>← Worker 2</span></div>`;
  const pass = frame >= 15 && switches === 0;
  return {
    art,
    values: [`${matched} / 2`, String(switches), score.toFixed(2)],
    pass,
    hint: switches
      ? "The workers exchanged IDs. Try weak boxes or predict motion."
      : pass
        ? "Both workers kept their IDs through the crossing."
        : !matched
          ? "The tracks have no match. Move past the forklift."
          : "Run past frame 14 to test both tracks.",
  };
}
export const still = () => print(panel, picture(18, false, false));
