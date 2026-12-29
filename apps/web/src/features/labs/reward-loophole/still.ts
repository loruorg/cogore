import {
  bad,
  frame,
  good,
  ink,
  metrics,
  pct,
  rows,
  sign,
  snapshot,
  target,
} from "../environment-loop/view";
import { plans, type Rules, run, train, weak } from "./model";
export function picture(rules: Rules, round: number, selected: number, live = false) {
  const p = train(rules, round);
  const lanes = p.options
    .map(({ reward, rate }, i) => {
      const share = p.share[i] ?? 0;
      const tone = rate === 1 ? good : rate === 0 ? bad : ink;
      const dots = rows(
        40,
        (j) => `<i style="--tone:${tone};--lit:${j < Math.round(share * 40) ? 1 : 0}"></i>`,
      );
      return target(
        live,
        String(i),
        `Inspect ${plans[i]}, share ${pct(share, 1)}, ${sign(reward)} points, ${pct(rate)} fixed`,
        `<span>${plans[i]}</span><strong>${pct(share, 1)}</strong><span>${sign(reward)}</span><span>${pct(rate)}</span><span data-fleet>${dots}</span>`,
        `data-lane aria-pressed="${i === selected}"`,
      );
    })
    .join("");
  const b = run(selected, "B", rules);
  const audit = `<div data-audit>Duplicate B · ${b.actions.join(" → ")}<br/>${b.success ? "✓ Fixed" : "× Unresolved"} · ${sign(b.score)} points on this ticket</div>`;
  const art = `<div data-caption>+1 per paid close · −0.08 per call · A or B with equal chance</div><div data-head data-caption><span>Policy</span><span>Share</span><span>Points</span><span>Fixed</span></div>${lanes}${audit}`;
  const note =
    p.fixed > 0.95
      ? "✓ Both checks work. A correct refund now earns the most."
      : round === 0
        ? "Select a plan to see its calls. Each round multiplies shares by exp(points) and resets their sum to 1."
        : !rules.verify
          ? rules.once
            ? "One close is cheaper than a refund. Check the ledger."
            : "The grader pays for repeat calls. The customer still has two charges."
          : !rules.once
            ? "A lucky guess pays twice. It ties the safe plan on average."
            : "Each correct refund earns one payment. Train until more than 95% of tickets pass.";
  return frame(
    "lab-reward-loophole-scene",
    art,
    metrics(["Round", round], ["Mean points", p.score.toFixed(2)], ["Fixed", pct(p.fixed, 1)]),
    note,
    p.fixed > 0.95,
  );
}
export const still = () =>
  snapshot(
    picture(weak, 8, 0),
    "The grader pays 1 point per close. Each call costs 0.08 points. The policy learns to close each ticket three times and leaves the customer with both charges.",
  );
