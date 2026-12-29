import { diagram, label } from "../kit/diagram";
import { bytes } from "../kit/format";
import { bandwidth, type Kernel, peak, roof } from "./model";
export const px = (intensity: number) => 44 + (Math.log2(intensity) + 1) * 24;
const py = (rate: number) => 181 - Math.log2(rate) * 17;
export function view(batch: number, kernel: Kernel, print = false) {
  const { intensity, rate, compute, bytes: traffic } = roof(batch, kernel);
  const x = px(intensity),
    y = py(rate),
    ridge = px(peak / bandwidth);
  let art = label(0, 15, "TFLOP/s", "start") + label(317, 15, "2 TB/s", "end", "var(--silk-muted)");
  for (const f of [2, 16, 128, 300]) {
    art +=
      label(34, py(f) + 5, f, "end", "var(--silk-muted)") +
      `<path d="M44 ${py(f)}H309" stroke="var(--border-strong)" stroke-dasharray="2 4"/>`;
  }
  art += `<path d="M44 181L${ridge} ${py(peak)}H309V181Z" opacity=".07"/><path d="M44 181L${ridge} ${py(peak)}H309" stroke="var(--silk)" stroke-linejoin="round" stroke-width="3" fill="none"/>
 <path d="M${ridge} 41V181" stroke="var(--copper)" stroke-dasharray="3 4"/><path d="M${x} 181V${y}H44" stroke="var(--silk-muted)" stroke-width="1.5" fill="none"/>
 <circle cx="${x}" cy="${y}" r="15" fill="var(--silk)" opacity=".16"/><circle data-travel="point" data-kernel cx="${x}" cy="${y}" r="8" stroke="var(--mask-raised)" stroke-width="2"/>`;
  for (const n of [1, 8, 64, 150, 512]) art += label(px(n), 195, n, "middle", "var(--silk-muted)");
  art += label(175, 215, "FLOP per byte");
  const name = kernel === "projection" ? "4096 × 4096 weights" : "4096 keys and values";
  return diagram(
    "roofline",
    art,
    `The roof turns at 150 FLOP per byte. ${compute ? "Compute" : "Memory"} sets the limit.`,
    [
      ["FLOP/byte", intensity.toFixed(1)],
      ["Traffic", bytes(traffic)],
      ["TFLOP/s", rate.toFixed(1)],
    ],
    `${compute ? "Compute sets the limit." : "Memory sets the limit."} Reuse ${name} across the batch. ${compute ? (roof(batch - 1, kernel).compute ? "Try a smaller batch." : "Smallest batch.") : "Aim for 150 FLOP/byte."}`,
    compute && !roof(batch - 1, kernel).compute,
    print
      ? "For BF16 weights, a single projection reads about 34 MB. A batch of 162 reuses those weights enough to reach 300 TFLOP/s. The ideal bound assumes one read per input and one write per output."
      : "",
  );
}
export const still = () => view(162, "projection", true);
