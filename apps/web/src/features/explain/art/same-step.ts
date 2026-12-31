import type { Explainer } from "../explain";

const gradients = [0.2, 0.002];
const largest = 0.2;
const rate = 0.01;
/** A constant gradient has a root of its own size, so the fraction is 1 at every scale. */
const move = (gradient: number) => (rate * gradient) / Math.abs(gradient);
const steps = [0, 1, 2];
const gap = 6;
const pitch = (480 + gap) / steps.length;
const wide = pitch - gap;
const lane = 104;
const high = 58;

/** Each gradient is divided by its own size. Then both weights move in equal steps. */
export default {
  id: "same-step",
  lesson: "adamw",
  section: "Read the scale of a step",
  after: 3,
  height: 2 * lane - 22,
  seconds: 7,
  art: gradients
    .map((gradient, i) => {
      const y = i * lane;
      return (
        `<text class="num" y="${y + 14}">${gradient}</text>` +
        // The hidden copy of the gradient keeps the divisor behind it at both text sizes.
        `<text class="num quiet root" y="${y + 14}"><tspan style="fill:none">${gradient}</tspan> / ${Math.abs(gradient)}</text>` +
        [...steps]
          .reverse()
          .map(
            (step) =>
              `<g class="step${step}">${step === 0 ? `<rect class="ink raw${i}" y="${y + 24}" width="480" height="${high}"/>` : `<rect class="ink" x="${step * pitch}" y="${y + 24}" width="${wide}" height="${high}" rx="10"/>`}<text class="num on-ink center told" x="${step * pitch + wide / 2}" y="${y + 59}">${move(gradient)}</text></g>`,
          )
          .join("")
      );
    })
    .join(""),
  css: `
.explain-same-step :is(.raw0, .raw1) { clip-path: inset(0 ${480 - wide}px 0 0 round 10px); }
.explain-same-step[data-live] {
  .root { animation: same-step-root var(--loop) linear infinite; }
  ${gradients.map((_, i) => `.raw${i} { animation: same-step-raw${i} var(--loop) var(--ease-in-out) infinite; }`).join("\n  ")}
  .told { animation: same-step-told var(--loop) linear infinite; }
  .step1 { animation: same-step-one var(--loop) var(--ease-in-out) infinite; }
  .step2 { animation: same-step-two var(--loop) var(--ease-in-out) infinite; }
}
@keyframes same-step-root { 0%, 12% { opacity: 0; } 17%, 100% { opacity: 1; } }
${gradients
  .map(
    (gradient, i) => `@keyframes same-step-raw${i} {
  0%, 21% { clip-path: inset(0 ${(480 * (1 - gradient / largest)).toFixed(1)}px 0 0 round 10px); }
  40%, 100% { clip-path: inset(0 ${480 - wide}px 0 0 round 10px); }
}`,
  )
  .join("\n")}
@keyframes same-step-told { 0%, 38% { opacity: 0; } 43%, 100% { opacity: 1; } }
@keyframes same-step-one {
  0%, 38% { transform: translateX(-${pitch}px); opacity: 0; }
  38.1%, 47% { transform: translateX(-${pitch}px); opacity: 1; }
  56%, 100% { transform: none; opacity: 1; }
}
@keyframes same-step-two {
  0%, 38% { transform: translateX(-${2 * pitch}px); opacity: 0; }
  38.1%, 47% { transform: translateX(-${2 * pitch}px); opacity: 1; }
  56%, 60% { transform: translateX(-${pitch}px); opacity: 1; }
  69%, 100% { transform: none; opacity: 1; }
}`,
} satisfies Explainer;
