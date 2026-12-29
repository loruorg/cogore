import { percent } from "../kit/format";
import { gauge } from "../kit/gauge";
import { initial, sample } from "./model";

export function draw(state: typeof initial) {
  const q = sample(state);
  const rows = q.rows.map((r, i) => {
    const score = state.scores[i] ?? 0;
    return `<div class="lab-sampler-row" data-out="${r.share === 0}">
 <b>${r.token}</b><div><span style="width:${(r.before * 100).toFixed(3)}%"></span><span style="width:${(r.share * 100).toFixed(3)}%"></span>
 <i data-travel="${i}" style="left:${(score / 4) * 100}%"></i></div><span>${score.toFixed(1)}</span><b>${r.masked ? "×" : percent(r.share, 1)}</b></div>`;
  });
  const note = q.good
    ? "Both Boolean values can pass."
    : q.count === 1
      ? "Only one token can pass. The sample is fixed."
      : "The sampler can still select an invalid value.";
  return (
    `<div class="lab-sampler-head"><samp>{"ok":</samp><span>Score</span><span>Sample</span></div>
 ${rows.join("")}` +
    gauge(
      [
        ["Tokens left", String(q.count)],
        ["Mass kept", percent(q.kept, 1)],
        ["Boolean", percent((q.rows[1]?.share ?? 0) + (q.rows[2]?.share ?? 0), 1)],
      ],
      note,
      q.good,
    )
  );
}
export function still() {
  return (
    `<div>${draw(initial)}</div>` +
    "<p>At temperature 1, min-p is 5% and top-p is 90%. Apply the Boolean rule before both filters to keep only true and false.</p>"
  );
}
