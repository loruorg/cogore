import { diagram, label } from "../kit/diagram";
import { best, trace } from "./model";
export const x = (ms: number) => 7 + ms * 4.75;
export function view(mask: number, print = false) {
  const { phases, time, peak, extra } = trace(mask);
  let art = label(5, 16, "Forward", "start") + label(315, 16, "Backward", "end");
  let ridge = "M7 187";
  for (const { start, duration, gb, kind, index } of phases) {
    const y = 187 - gb * 5.7;
    const w = duration * 4.75;
    const redo = kind === "redo";
    art += `<rect data-travel="${kind}-${index}" x="${x(start)}" y="${y}" width="${w - 0.7}" height="${187 - y}" fill="var(--silk)" opacity="${redo ? 0.95 : kind === "forward" ? 0.35 : 0.18}"><title>Layer ${index + 1}, ${kind}, ${gb} GB</title></rect>`;
    ridge += `V${y}H${x(start + duration)}`;
    if (redo) art += `<circle cx="${x(start) + w / 2}" cy="${y - 8}" r="3"/>`;
  }
  art +=
    `<path d="${ridge}V187" fill="none" stroke="var(--silk)" stroke-width="2" stroke-linejoin="round"/><path d="M5 96H315" stroke="var(--mask-raised)" stroke-width="3"/><path d="M5 96H315" stroke="${peak > 16 ? "var(--hot)" : "var(--ok)"}" stroke-width="2" stroke-dasharray="5 3"/><rect x="260" y="83" width="60" height="25" fill="var(--mask-raised)" rx="4"/>` +
    label(315, 101, "16 GB", "end");
  for (const t of [0, 16, 32, 48, 64])
    art += label(
      x(t),
      212,
      t === 64 ? "64 ms" : t,
      t === 0 ? "start" : t === 64 ? "end" : "middle",
      "var(--silk-muted)",
    );
  return diagram(
    "recompute-timeline",
    art,
    `Six layers. Peak activation memory is ${peak} GB. Extra forward passes cost ${extra} ms.`,
    [
      ["Peak", `${peak} GB`],
      ["Extra", `${extra} ms`],
      ["Step", `${time} ms`],
    ],
    peak > 16
      ? `Peak is ${peak - 16} GB too high. Keep each 1 GB input. Rebuild the larger outputs first.`
      : extra === best
        ? "Lowest cost. The solid strips show the extra forward passes."
        : "The step fits. Store more outputs to remove some extra passes.",
    peak <= 16 && extra === best,
    print
      ? "Recompute layers 1, 3 and 5. The extra passes cost 3, 2 and 1 ms. Peak memory falls from 26 GB to 15 GB. Recomputing the last layer alone saves no peak memory."
      : "",
  );
}
export const still = () => view(21, true);
