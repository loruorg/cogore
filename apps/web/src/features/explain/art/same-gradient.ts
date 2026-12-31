import type { Explainer } from "../explain";

const local = [3, 5, -2, 2];
const sum = local.reduce((total, gradient) => total + gradient, 0);
const mean = sum / local.length;
const weight = 0.7;
const next = weight - 0.01 * mean;
const unit = 13;
const zero = sum * unit;
const below = 2 * unit;
const pitch = 124;
const wide = 108;
const box = zero + below + 20;

/** Percent of the loop where the sum arrives, the mean arrives and the weights move. */
const at = { sum: 28, mean: 54, step: 72 };
const slide = 12;
/** The part of a full bar that shows a value above or below zero. */
const show = (value: number) =>
  value < 0
    ? `clip-path: inset(${sum * unit}px 0 ${below + value * unit}px 0 round 8px)`
    : `clip-path: inset(${(sum - value) * unit}px 0 ${below}px 0 round 8px)`;
const lift = (value: number) => `transform: translateY(${-Math.max(value, 0) * unit}px)`;
const states = (gradient: number, style: (value: number) => string) =>
  `0%, ${at.sum - slide}% { ${style(gradient)}; } ${at.sum}%, ${at.mean - slide}% { ${style(sum)}; } ${at.mean}%, 100% { ${style(mean)}; }`;
/** The number changes in the middle of the move of its bar. */
const keys = (gradient: number) => {
  const [up = 0, down = 0] = [at.sum, at.mean].map((end) => (end - slide / 2) / 100);
  return `${up}:${gradient} ${up + 0.0001}:${sum} ${down}:${sum} ${down + 0.0001}:${mean}`;
};

/** Four local gradients become one mean, so four copies of a weight stay equal. */
export default {
  id: "same-gradient",
  lesson: "data-parallelism",
  section: "One optimizer step on four replicas",
  after: 2,
  height: box + 46,
  seconds: 7.5,
  art:
    `<path class="rule" d="M0 ${zero}H480"/><path class="line exchange" pathLength="1" d="M0 ${zero}H480"/>` +
    local
      .map((gradient, rank) => {
        const x = rank * pitch;
        const center = x + wide / 2;
        const full = `x="${x}" y="${zero - sum * unit}" width="${wide}" height="${sum * unit + below}"`;
        return (
          `<rect class="soft" ${full} style="${show(gradient)}"/>` +
          `<rect class="ink bar${rank}" ${full} style="${show(mean)}"/>` +
          `<rect class="ink used" x="${x + 4}" y="${zero - mean * unit}" width="${wide - 8}" height="${mean * unit}" rx="8"/>` +
          `<text class="num on-ink center top${rank}" x="${center}" y="${zero + 18}" style="${lift(mean)}" data-keys="${keys(gradient)}">${mean}</text>` +
          `<rect class="soft" x="${x}" y="${box}" width="${wide}" height="46" rx="10"/>` +
          `<text class="num center old" x="${center}" y="${box + 29}">${weight}</text><text class="num center new" x="${center}" y="${box + 29}">${next.toFixed(2)}</text>`
        );
      })
      .join(""),
  css: `
.explain-same-gradient :is(.old, .used, .exchange) { opacity: 0; }
.explain-same-gradient .exchange { stroke-dasharray: 0.3 2; }
.explain-same-gradient[data-live] {
  ${local.map((_, rank) => `.bar${rank} { animation: same-gradient-bar${rank} var(--loop) var(--ease-in-out) infinite; } .top${rank} { animation: same-gradient-top${rank} var(--loop) var(--ease-in-out) infinite; }`).join("\n  ")}
  .exchange { animation: same-gradient-exchange var(--loop) var(--ease-in-out) infinite; }
  .used { animation: same-gradient-used var(--loop) var(--ease-in-out) infinite; }
  .old { animation: same-gradient-old var(--loop) linear infinite; }
  .new { animation: same-gradient-new var(--loop) linear infinite; }
}
${local
  .map(
    (gradient, rank) =>
      `@keyframes same-gradient-bar${rank} { ${states(gradient, show)} }
@keyframes same-gradient-top${rank} { ${states(gradient, lift)} }`,
  )
  .join("\n")}
@keyframes same-gradient-exchange {
  0%, 5.9% { stroke-dashoffset: 0.3; opacity: 0; }
  6% { stroke-dashoffset: 0.3; opacity: 1; }
  20% { stroke-dashoffset: -1; opacity: 1; }
  20.1%, 100% { stroke-dashoffset: -1; opacity: 0; }
}
@keyframes same-gradient-used {
  0%, ${at.step - slide}% { transform: none; opacity: 0; }
  ${at.step - slide + 0.1}% { transform: none; opacity: 1; }
  ${at.step}% { transform: translateY(${box + 10 - zero + mean * unit}px); opacity: 1; }
  ${at.step + 0.1}%, 100% { transform: translateY(${box + 10 - zero + mean * unit}px); opacity: 0; }
}
@keyframes same-gradient-old { 0%, ${at.step - 3}% { opacity: 1; } ${at.step}%, 100% { opacity: 0; } }
@keyframes same-gradient-new { 0%, ${at.step - 3}% { opacity: 0; } ${at.step}%, 100% { opacity: 1; } }`,
} satisfies Explainer;
