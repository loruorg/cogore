import { ease } from "../ease";
import type { Explainer } from "../explain";

const near = 10;
const far = 54;
const times = [near, 11, 12, 13, far];
const mean = times.reduce((sum, time) => sum + time, 0) / times.length;
const median = 12;
/** Pixels for a minute: across and up, so the square of an error is a square. */
const unit = 5.3;
const ground = 240;
const x = (time: number) => +(12 + (time - near) * unit).toFixed(2);

const slide = [0.36, 0.64] as const;
const moments = Array.from({ length: 13 }, (_, index) => index / 12);
const guess = (t: number) => median + (mean - median) * ease(t);
const when = (t: number) => slide[0] + (slide[1] - slide[0]) * t;
const frames = (scale: (guess: number) => number) =>
  moments
    .map(
      (t) => `${(when(t) * 100).toFixed(2)}% { transform: scale(${scale(guess(t)).toFixed(4)}); }`,
    )
    .join(" ");
const keys = moments.map((t) => `${when(t).toFixed(4)}:${guess(t).toFixed(2)}`).join(" ");

/** Each square has one corner on its delivery and grows toward the prediction. */
const square = (time: number, index: number) => {
  const side = Math.abs(mean - time) * unit;
  const left = time < mean ? 0 : -side;
  return (
    `<g transform="translate(${x(time)} ${ground})"><rect class="${time === far ? "soft" : "mid"} side side-${index}" ` +
    `x="${left.toFixed(2)}" y="${-side.toFixed(2)}" width="${side.toFixed(2)}" height="${side.toFixed(2)}"/></g>`
  );
};

/** Squared errors as squares: the far delivery pulls the best constant from 12 to 20. */
export default {
  id: "loss-squares",
  lesson: "learning-from-examples",
  section: "The loss decides what the model predicts",
  after: 1,
  height: 286,
  seconds: 7.5,
  art:
    `<g class="squares">${times.map(square).join("")}</g>` +
    `<text class="center num cost" x="${x((median + far) / 2)}" y="${ground - 100}">1,764</text>` +
    `<path class="line" d="M${x(near)} ${ground}H${x(far)}"/>` +
    `<g transform="translate(${x(median)})"><g class="guess"><path class="line" d="M0 0V${ground}"/><text class="center num" y="276" data-keys="0:12 ${keys} 1:20">20</text></g></g>` +
    times
      .map((time) => `<circle class="ink time" cx="${x(time)}" cy="${ground}" r="9"/>`)
      .join("") +
    `<text class="center num quiet median" x="${x(median)}" y="276">12</text>` +
    `<text class="center num quiet" x="${x(far)}" y="276">54</text>` +
    `<text class="quiet" x="300" y="98">absolute error</text><text class="big num" x="300" y="136">12</text>` +
    `<g class="squared"><text class="quiet" x="300" y="205">squared error</text><text class="big num" x="300" y="243" data-keys="0:12 ${keys} 1:20">20</text></g>`,
  css: `
.explain-loss-squares {
  .side { stroke: var(--mask); stroke-width: 1.5; }
  .time { stroke: var(--mask); stroke-width: 2; }
  .guess { transform: translateX(${(mean - median) * unit}px); }
  .cost { opacity: 0; }
}
.explain-loss-squares[data-live] {
  ${times.map((_, index) => `.side-${index} { animation: loss-squares-${index} var(--loop) linear infinite; }`).join("\n  ")}
  .guess { animation: loss-squares-guess var(--loop) cubic-bezier(.3333, 0, .6667, 1) infinite; }
  .cost { animation: loss-squares-cost var(--loop) linear infinite; }
  .median { animation: loss-squares-median var(--loop) linear infinite; }
  .squared { animation: loss-squares-squared var(--loop) linear infinite; }
}
${times
  .map((time, index) => {
    const scale = (value: number) =>
      (time < mean ? value - time : time - value) / Math.abs(mean - time);
    return `@keyframes loss-squares-${index} { 0%, 10% { transform: scale(0); } 24% { transform: scale(${scale(median).toFixed(4)}); } ${frames(scale)} 100% { transform: none; } }`;
  })
  .join("\n")}
@keyframes loss-squares-guess { 0%, ${slide[0] * 100}% { transform: none; } ${slide[1] * 100}%, 100% { transform: translateX(${(mean - median) * unit}px); } }
@keyframes loss-squares-cost { 0%, 22% { opacity: 0; } 26%, 35% { opacity: 1; } 39%, 100% { opacity: 0; } }
@keyframes loss-squares-median { 0%, 50% { opacity: 0; } 58%, 100% { opacity: 1; } }
@keyframes loss-squares-squared { 0%, 11% { opacity: 0; } 14%, 100% { opacity: 1; } }`,
} satisfies Explainer;
