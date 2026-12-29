import { gauge } from "../kit/gauge";
import { initial, limit, quantize } from "./model";

export function draw(state: typeof initial) {
  const q = quantize(state);
  const rows = q.channels.map((c, i) => {
    // The first two channels use a magnified view. A dot and a square share one x axis.
    const extent = i === 2 ? 10 : 2;
    const x = (n: number) => 50 + (48 * n) / extent;
    const ticks = Array.from({ length: limit * 2 + 1 }, (_, index) => c.scale * (index - limit))
      .filter((n) => Math.abs(n) <= extent)
      .map(
        (n) =>
          `<path d="M${x(n)} 28v24" stroke="var(--copper)" stroke-width="${n === 0 ? 2 : 1}" vector-effect="non-scaling-stroke"/>`,
      )
      .join("");
    const marks = c.weights.map((w, j) => {
      const special = i === 2 && j === 5;
      const l = x(w.x),
        r = x(w.y);
      return {
        connector: `<path d="M${l} 9L${r} 40" stroke="${w.clipped ? "var(--hot)" : "var(--silk-muted)"}" vector-effect="non-scaling-stroke" stroke-width="1.5"/>`,
        symbol: `<circle cx="${l}%" cy="9" r="${special ? 12 : 4}" fill="${w.clipped ? "var(--hot)" : "var(--silk)"}"/>${special ? `<circle cx="${l}%" cy="9" r="6" fill="var(--mask-raised)"/>` : ""}<rect data-travel="level-${i}-${j}" x="${r}%" y="36" width="8" height="8" transform="translate(-4)" fill="var(--silk)"/>`,
      };
    });
    const connectors = marks.map((mark) => mark.connector);
    const symbols = marks.map((mark) => mark.symbol);
    return `<div class="lab-quantize-weights-row"><div><b>${"ABC"[i]} · ±${extent}</b><span>${i === 2 ? `Peak ${state.peak.toFixed(1)} ↔` : ""} </span><span>Step ${c.scale.toFixed(3)}</span></div>
   <svg width="100%" height="54" aria-hidden="true"><svg width="100%" height="54" viewBox="0 0 100 54" preserveAspectRatio="none">${ticks}${connectors.join("")}</svg>${symbols.join("")}</svg></div>`;
  });
  return (
    `<div class="lab-quantize-weights-channels">${rows.join("")}</div>` +
    gauge(
      [
        ["Mean sq. error", q.mse.toFixed(4)],
        ["Zero weights", String(q.zeros)],
        ["Clipped", String(q.clipped)],
      ],
      q.clipped
        ? "Clipping moves the outlier to the last level."
        : state.perChannel
          ? "Only channel C needs the full range."
          : "One outlier sets the step for all three channels.",
      q.mse < 0.05 && state.peak === 8,
    )
  );
}
export function still() {
  return (
    `<div>${draw(initial)}</div>` +
    "<p>Each dot moves to a square on a 4-bit grid. All channels use the same step. A separate scale for each channel gives an error of " +
    quantize({ ...initial, perChannel: true }).mse.toFixed(4) +
    ".</p>"
  );
}
