import { rotation, start } from "./model";
export const point = (v: { x: number; y: number }, r: number) => ({
  x: 140 + r * v.x,
  y: 140 - r * v.y,
});
export function dial(input: typeof start) {
  const { a, b } = rotation(input);
  const hand = (v: typeof a, r: number, text: string) => {
    const { x, y } = point(v, r);
    return `<path d="M140 140 L${x} ${y}" stroke="currentColor" stroke-width="3" ${text === "K" ? 'stroke-dasharray="5 4"' : ""}/><circle cx="${x}" cy="${y}" r="18" fill="var(--silk)"/><text x="${x}" y="${y + 6}" text-anchor="middle" font-size="17" fill="var(--mask)">${text}</text>`;
  };
  const arc = Math.atan2(Math.sin(a.angle - b.angle), Math.cos(a.angle - b.angle));
  const from = point(b, 46),
    to = point(a, 46);
  return `<svg viewBox="0 0 280 280" aria-hidden="true">
 ${[70, 116].map((r) => `<circle cx="140" cy="140" r="${r}" fill="none" stroke="var(--copper)" stroke-dasharray="1 5" stroke-width="3"/>`).join("")}
 <path d="M140 140L${from.x} ${from.y}A46 46 0 0 ${arc > 0 ? 0 : 1} ${to.x} ${to.y}Z" fill="var(--silk)" opacity=".18"/>
 ${hand(a, 116, "Q")}${hand(b, 70, "K")}<circle cx="140" cy="140" r="5" fill="currentColor"/></svg>`;
}
export function report(input: typeof start) {
  const { distance, score } = rotation(input);
  return `<div class="lab-readouts"><dl><div><dt>Q and K</dt><dd>${input.q}, ${input.k}</dd></div><div><dt>Q − K</dt><dd>${distance}</dd></div><div><dt>Score</dt><dd data-lab-solved="${score < -0.95}" data-state="${score < -0.95 ? "good" : ""}">${score < -0.95 ? "✓ " : ""}${score.toFixed(3)}</dd></div></dl></div><small>Score = cos(${((distance * 0.1) / input.stretch).toFixed(3)} rad)</small>`;
}
export const caption = "Tap Q or K for one token. At 1×, each token turns the pair by 0.1 rad.";
export const still = () =>
  `<div class="lab-rotary-dial-scene"><div class="lab-rotary-dial-face"><div class="lab-rotary-dial-dial">${dial(start)}</div><div class="lab-rotary-dial-info">${report(start)}</div></div><p>At Q 34 and K 22 the score stays the same. A 4× stretch changes it to ${rotation({ ...start, stretch: 4 }).score.toFixed(3)}.</p><small>${caption}</small></div>`;
