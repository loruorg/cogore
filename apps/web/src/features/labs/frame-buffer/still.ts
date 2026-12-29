import { choice, print, range } from "../decode-balance/panel";
import { box, dock, forklift, ink, pallet, worker } from "../suppress-boxes/dock";
import { duration, replay } from "./model";
export const panel = {
  id: "frame-buffer",
  labels: ["Result age", "Dropped", "Processed"],
  dials: [
    range("Time per frame", 80, 30, 120, (n) => `${n} ms`, 10),
    choice("Full buffer", ["Wait", "Oldest", "Newest"]),
  ],
  actions: ["Run", "Reset"],
  note: "The camera gives 25 frames/s. Wait pauses capture. Oldest and Newest drop a frame when the buffer is full.",
};
function image(time: number, output: boolean) {
  const x = 45 + time / 4.5;
  return dock(
    `Dock at ${time} ms`,
    pallet(56, 41, 1.2) +
      pallet(304, 42, 1.2) +
      forklift(x, 98, 1, 180) +
      worker(180, 150, 1.4, 28) +
      (output ? box(x, 98, 92, 60, ink) : ""),
  );
}
export function picture(
  ms: number,
  capacity: number,
  policy: number,
  time = duration,
  live = false,
) {
  const a = replay(ms, capacity, policy, time);
  const output = a.result;
  const slots = Array.from({ length: 4 }, (_, i) => {
    const frame = a.queue[i];
    return `<button type="button" data-pick="${i + 1}" aria-label="Set buffer to ${i + 1} frames" aria-pressed="${capacity === i + 1}" ${live ? "" : "disabled"} data-available="${i < capacity}" data-filled="${!!frame}">
  ${i >= capacity ? "+" : frame ? `#${frame.id}` : "Empty"}</button>`;
  }).join("");
  const art = `<div class="lab-frame-buffer-streams"><div><div data-caption><b>Camera</b><span>${time} ms</span></div>${image(time, false)}</div>
 <div><div data-caption><b>Result</b><span>${output ? `${output.capture} ms` : "Pending"}</span></div>
 ${output ? image(output.capture, true) : "<div data-wait></div>"}</div></div>
 <div data-caption><b>Buffer · ${a.queue.length} / ${capacity}</b><span>${a.working ? `In process · #${a.working.id}` : "Worker idle"}</span></div>
 <div class="lab-frame-buffer-slots">${slots}</div>`;
  const pass = !!output && a.latency <= 120;
  return {
    art,
    values: [output ? `${a.latency} ms` : "Pending", String(a.drops), String(a.done)],
    pass,
    hint: !output
      ? "The first frame is in process."
      : pass
        ? a.drops
          ? "The result is on time. Some frames were lost."
          : "The worker meets the limit without dropping a frame."
        : policy === 0
          ? "The decoder has to wait. Tap a slot to reduce capacity."
          : policy === 2
            ? "The oldest frames stay in the queue. Try dropping them."
            : "Tap the first slot to keep only one waiting frame.",
  };
}
export const still = () => print(panel, picture(80, 3, 0));
