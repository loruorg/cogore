import {
  dot,
  faint,
  frame,
  good,
  ink,
  metrics,
  pct,
  snapshot,
  svg,
} from "../environment-loop/view";
import { close, noise, sample, steps } from "./model";
export function picture(
  n: number,
  guidance: number,
  seed: number,
  points = sample(n, guidance, seed),
) {
  const hits = points.filter(close).length / points.length;
  const scale = Math.min(
    99 / Math.sqrt(1 + 3.6 * noise(n) ** 2),
    ...points.map((p) => Math.min(153 / Math.abs(p.x), 118 / Math.abs(p.y))),
  );
  const marks = points
    .map((p) => dot(158 + p.x * scale, 123 + p.y * scale, 2.35, close(p) ? good : ink))
    .join("");
  const ring = `<circle cx="158" cy="123" r="${scale}" stroke="${faint}" stroke-dasharray="3 5" fill="none"/>`;
  const cursor = `<path d="M16 261H300" stroke="${faint}" stroke-width="2"/><g transform="translate(${16 + (284 * n) / steps} 261)"><circle r="13" fill="${ink}"/><path d="M-7 0H7 M-3 -4L-7 0 -3 4 M3 -4L7 0 3 4" fill="none" stroke="var(--mask-raised)" stroke-width="2"/></g>`;
  const art = `<div data-cloud data-drag>${svg(316, 278, "The dashed circle has radius one. Solid points show the sample.", ring + marks + cursor)}</div><div data-caption>192 points · Target radius 1 ± 0.12 · View follows noise</div>`;
  const note =
    n < steps
      ? "The model learned a ring and a line. Run with zero guidance, then try a value of 1."
      : hits >= 0.9
        ? "✓ Most points reached the ring. Increase guidance to see which parts lose samples."
        : "Too many points missed the ring. Change guidance to run the same noise again.";
  return frame(
    "lab-denoise-steps-scene",
    art,
    metrics(["Step", `${n} / 24`], ["Noise σ", noise(n).toFixed(2)], ["On ring", pct(hits, 1)]),
    note,
    n === steps && hits >= 0.9,
  );
}
export const still = () =>
  snapshot(
    picture(24, 0, 42),
    "With guidance at zero, the denoiser keeps the line through the ring. Guidance of 1 uses only the ring prediction. Larger values extrapolate beyond it.",
  );
