import { choice, print, range } from "../decode-balance/panel";
import { schedule } from "./model";
export const panel = {
  id: "overlap-timeline",
  labels: ["GPU gap", "Stop seen", "Run ends"],
  dials: [range("CPU overlap", 0, 0, 4, (n) => `${n} ms`), choice("After stop", ["Keep", "Flush"])],
  actions: ["Reset"],
  note: "The CPU needs 4 ms. The GPU needs 8 ms. A ? reserves a token until the GPU returns it.",
};
export function picture(overlap: number, flush: boolean) {
  const a = schedule(overlap, flush);
  const lane = (gpu: boolean) =>
    a.slots
      .map((s, i) => {
        const t = gpu ? s.gpu : s.cpu;
        return `<span data-travel="${gpu}-${i}" style="left:${(100 * t) / 48}%;width:${(100 * (gpu ? 8 : 4)) / 48}%" data-late="${i === 3}" data-step="${i}">${gpu ? i + 1 : s.placeholder ? "?" : i + 1}</span>`;
      })
      .join("");
  const tokens = ["A", "B", "Stop", ...(overlap ? [flush ? "×" : "D"] : [])];
  const art = `<div data-caption><b>Step start</b><span>Stop at step 3</span></div>
 <div class="lab-overlap-timeline-chart"><div data-axis>${[0, 12, 24, 36, 48].map((t) => `<span>${t}</span>`).join("")}</div>
 <b>CPU</b><div data-cpu>${lane(false)}</div>
 <b>GPU</b><div data-gpu>${lane(true)}
 <i style="left:${(a.stop / 48) * 100}%"></i></div>
 <b>Out</b><div data-out>${tokens.map((word, i) => `<span data-late="${i === 3}">${word}</span>`).join("")}</div></div>`;
  return {
    art,
    values: [`${a.gap} ms`, `${a.stop} ms`, `${a.end} ms`],
    pass: !a.gap && !a.leak,
    hint: a.gap
      ? "Move CPU step 2 left until the GPU steps touch."
      : a.leak
        ? "Step 4 was in the queue. Its token got past the stop."
        : "No gap. The GPU finishes step 4, but the output stops at step 3.",
  };
}
export const still = () => print(panel, picture(0, false));
