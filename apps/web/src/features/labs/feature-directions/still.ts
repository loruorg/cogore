import {
  bad,
  base,
  dim,
  dot,
  faint,
  frame,
  good,
  ink,
  label,
  line,
  metrics,
  pct,
  snapshot,
  svg,
  target,
} from "../environment-loop/view";
import { decode, directions, expected, initial } from "./model";

const names = "ABCDE";
export function picture(active: boolean[], angle: number, p: number, live = false) {
  const { z, values, error } = decode(active, angle);
  const unit = Math.min(75, 84 / Math.hypot(z.x, z.y));
  const rays = directions(angle)
    .map((u, i) => {
      const x = 114 + u.x * unit,
        y = 114 + u.y * unit;
      const tone = active[i] ? ink : faint;
      const near = i > 0 && Math.abs(angle - i * 72) < 16;
      const turn = i === 0 ? angle : i * 72;
      const offset = near ? (turn <= angle ? -15 : 15) : 0;
      const t = ((turn + offset) * Math.PI) / 180;
      return (
        line(114, 114, x, y, active[i] ? ink : dim, active[i] ? 3 : 1.8) +
        (i === 0
          ? `<circle cx="${x}" cy="${y}" r="10" stroke="${ink}" stroke-width="2.5" fill="${base}"/>`
          : "") +
        dot(x, y, 6, tone) +
        (active[i] ? "" : dot(x, y, 3.5, base)) +
        label(114 + Math.sin(t) * 100, 119 - Math.cos(t) * 100, names[i] ?? "", 16, tone)
      );
    })
    .join("");
  const x = 114 + z.x * unit,
    y = 114 + z.y * unit;
  const point = `<path data-travel="sum" d="M0 -7 7 0 0 7 -7 0Z" fill="${good}" transform="translate(${x} ${y})"/>`;
  const diagram = svg(
    228,
    228,
    "Five feature directions and their sum. The diamond marks the sum.",
    `<circle cx="114" cy="114" r="${unit}" fill="none" stroke="${dim}" stroke-width="1.5"/>${rays}${line(114, 114, x, y, good, 2.5)}${point}`,
  );
  const buttons = values
    .map((v, i) =>
      target(
        live,
        String(i),
        `Feature ${names[i]}, input ${Number(active[i])}, output ${v.toFixed(2)}`,
        `<b>${names[i]} ${active[i] ? "✓" : "○"}</b><span style="color:${(v >= 0.5) !== active[i] ? bad : ink}">${v.toFixed(2)}</span>`,
        `data-feature aria-pressed="${active[i]}"`,
      ),
    )
    .join("");
  const art = `<div data-drag>${diagram}</div><div data-caption>◆ Sum · Select inputs · Decoded values below</div><div data-inputs>${buttons}</div>`;
  const note =
    active.some(Boolean) && values.every((v) => v < 0.001)
      ? "The directions cancel. No feature survives. Less frequent activity makes such collisions rare."
      : "Drag A to rotate it. The mean error covers all 32 input patterns with independent features.";
  return frame(
    "lab-feature-directions-scene",
    art,
    metrics(
      ["This error", error.toFixed(3)],
      ["Mean error", expected(p, angle).toFixed(3)],
      ["Activity", pct(p)],
    ),
    note,
    active.some(Boolean) && values.every((v) => v < 0.001),
  );
}
export const still = () =>
  snapshot(
    picture(initial, 0, 0.5),
    "The active features A and B each add 0.31 to the other output. With all five on, the vectors cancel. Error is mean squared reconstruction error per feature.",
  );
