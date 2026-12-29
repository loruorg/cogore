import { frame, metrics, pct, sign, snapshot, target } from "../environment-loop/view";
import { fit } from "./model";

export function picture(a: number, b: number, live = false) {
  const f = fit(a, b);
  const lead = f.lo > 0;
  const players = [a, b]
    .map((votes, index) => {
      const name = index ? "B" : "A";
      return target(
        live,
        index ? "b" : "a",
        `Vote for ${name}`,
        `<b>+ Vote ${name}</b><span>${votes} votes · ${Math.round(index ? f.b : f.a)} pts</span><i style="transform:scaleX(${votes / f.n})"></i>`,
        "data-player",
      );
    })
    .join("");
  const art = `<div data-players>${players}</div>
 <div data-bounds><b>A wins ${pct(f.p, 1)}</b><span>${f.n} votes</span></div>
 <div data-interval><div data-bounds><span>B leads</span><b>Tie</b><span>A leads</span></div>
 <div data-axis><i style="left:${100 * f.lower}%;width:${100 * (f.upper - f.lower)}%"></i><b data-travel="share" style="left:${100 * f.p}%"></b></div>
 <div data-bounds><span>0%</span><span>50%</span><span>100%</span></div></div>
 <div data-caption>95% interval for A's share · ${pct(f.lower, 1)} to ${pct(f.upper, 1)}</div>`;
  return frame(
    "lab-arena-ratings-scene",
    art,
    metrics(
      ["Low (pts)", sign(f.lo, 0)],
      ["A − B (pts)", sign(f.gap, 0)],
      ["High (pts)", sign(f.hi, 0)],
    ),
    lead
      ? "✓ The full interval is above 50%. Add equal votes to see the gap shrink."
      : f.hi < 0
        ? "B leads. Vote for A to move the interval right."
        : "The interval still includes a tie. Vote for A to move it right.",
    lead,
  );
}
export const still = () =>
  snapshot(
    picture(6, 4),
    "A wins six of ten votes. The gap is 400 × log₁₀(6 ÷ 4), about 70 points. The 95% Wilson interval includes 50%.",
  );
