import type { Explainer } from "../explain";

/** The score m = 2w moves twice as far as w. The loss moves by -0.269 of the score. */
const slopes = [2, -1 / (1 + Math.E)] as const;
const rest = 122;
const push = 50;
const pivots = [24, 384] as const;
const w = 114;
const m = 204;
const loss = +(pivots[1] + (pivots[1] - m) * -slopes[1]).toFixed(1);
const moved = { w: push, m: push * slopes[0], loss: push * slopes[0] * slopes[1] };

/** A shear moves each point of a lever straight up, by its distance from the pivot. */
const lever = (from: number, to: number, pivot: number) =>
  `<g class="go" style="--end:skewY(${((Math.atan(moved.m / (pivot - m)) * 180) / Math.PI).toFixed(3)}deg);transform-origin:${pivot}px ${rest}px"><path class="line" d="M${from} ${rest}H${to}"/></g>`;
const knob = (name: string, at: number, up: number) =>
  `<path class="trace go bar" style="--start:scaleY(0);--end:scaleY(${(up / 100).toFixed(3)});transform-origin:0 ${rest}px" d="M${at} ${rest}v-100"/>` +
  `<g class="go" style="--end:translateY(${(-up).toFixed(1)}px)"><circle class="ink" cx="${at}" cy="${rest}" r="18"/><text class="on-ink center" x="${at}" y="${rest + 5}">${name}</text></g>`;

/** A push on w runs through two levers to the loss. */
export default {
  id: "chain-levers",
  lesson: "derivatives-and-chain-rule",
  section: "Multiply along a path, add over paths",
  height: 232,
  seconds: 5,
  art:
    pivots
      .map((at) => `<path class="mid" d="M${at} ${rest + 6}L${at + 18} ${rest + 40}H${at - 18}Z"/>`)
      .join("") +
    `<path class="rule dash" d="M0 ${rest}H480"/>` +
    lever(pivots[0], m, pivots[0]) +
    lever(m, loss, pivots[1]) +
    knob("w", w, moved.w) +
    knob("m", m, moved.m) +
    knob("L", loss, moved.loss) +
    `<text class="num center" x="${w}" y="222">× 2</text>` +
    `<text class="num center" x="${(m + pivots[1]) / 2}" y="222">× −0.269</text>` +
    `<text class="num center" x="${loss}" y="222">= −0.538</text>`,
  css: `
.explain-chain-levers {
  .go { transform: var(--end); }
  .bar { vector-effect: non-scaling-stroke; stroke-width: 6; }
  .line { stroke-width: 10; }
}
.explain-chain-levers[data-live] .go {
  animation: chain-levers-go var(--loop) var(--ease-in-out) infinite;
}
@keyframes chain-levers-go {
  0%, 10% { transform: var(--start, none); }
  44%, 100% { transform: var(--end); }
}`,
} satisfies Explainer;
