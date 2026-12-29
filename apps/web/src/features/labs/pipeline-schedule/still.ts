import { diagram, label } from "../kit/diagram";
import { percent } from "../kit/format";
import { type Mode, schedule } from "./model";
export const sx = 3.4;
export function view(count: number, mode: Mode, print = false) {
  const { rows, time, ms, idle, peak } = schedule(count, mode);
  const edge = 42 + ms * sx;
  let art =
    '<rect x="5" y="6" width="14" height="14" rx="3"/>' +
    label(26, 18, "Forward", "start") +
    '<rect x="109" y="6" width="14" height="14" rx="3" fill="var(--copper)"/>' +
    label(130, 18, "Backward", "start") +
    label(315, 18, "· Idle", "end", "var(--silk-muted)");
  rows.forEach((row, i) => {
    const y = 42 + i * 37;
    art += label(1, y + 18, `G${i}`, "start");
    for (let t = 0; t < time; t++)
      art += `<circle cx="${42 + ((t + 0.5) * ms * sx) / time}" cy="${y + 13}" r="1.2" fill="var(--copper)"/>`;
    for (const { start, back, batch, layer } of row) {
      const w = (ms * sx) / time;
      art += `<rect x="${42 + start * w}" y="${y + (layer >= 4 ? 5 : 0)}" width="${w - 0.6}" height="${mode === "split" ? 21 : 26}" rx="1" fill="${back ? "var(--copper)" : "var(--silk)"}"><title>Batch ${batch + 1}, stage ${layer + 1}</title></rect>`;
    }
  });
  for (const t of [0, 20, 40, 60, 80])
    art += label(42 + t * sx, 213, t, t === 80 ? "end" : "middle", "var(--silk-muted)");
  art +=
    label(1, 213, "ms", "start", "var(--silk-muted)") +
    `<path d="M${edge + 2} 34V190" stroke="var(--silk)" stroke-width="1.5"/><circle cx="${edge + 2}" cy="190" r="6"/><path data-time d="M42 36V180" stroke="var(--silk-muted)" stroke-width="2"/>`;
  const fits = peak <= 6;
  return diagram(
    "pipeline-schedule",
    art,
    `Four GPU rows. ${count} microbatches. ${ms} ms from start to finish.`,
    [
      ["Idle", percent(idle, 1)],
      ["Peak sets", String(peak)],
      ["Step", `${ms} ms`],
    ],
    !fits
      ? "Memory full. Start backward passes sooner to free activations."
      : mode === "split"
        ? "Two half stages per GPU reduce idle time. Each half takes 1 ms."
        : mode === "alternate"
          ? "1F1B frees activations early. Each pass still takes 2 ms."
          : "Each GPU stores all forward results before the first backward pass.",
    fits && ms < 5 * count,
    print
      ? "With eight microbatches, running all forward passes first takes 44 ms and holds eight sets. Alternating forward and backward passes takes the same time and holds four. Two half stages take 38 ms."
      : "",
  );
}
export const still = () => view(8, "split", true);
