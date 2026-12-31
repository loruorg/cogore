import { ease } from "../ease";
import type { Explainer } from "../explain";

const branches = 96;
/** Pixels for one write. The stream before write k is as long as the root of k. */
const unit = 47;
const longest = Math.sqrt(branches);
const from = 0.16;
const to = 0.66;

const size = (t: number) => 1 + (longest - 1) * ease(t);
const degrees = (length: number) => (Math.atan(1 / length) * 180) / Math.PI;
const whole = Math.hypot(longest, 1);
/** The new stream: the long side of the triangle, turned up to the end of the write. */
const turned = (length: number) =>
  `rotate(${-degrees(length).toFixed(2)}deg) scaleX(${(Math.hypot(length, 1) / whole).toFixed(4)})`;

const moments = Array.from({ length: 21 }, (_, index) => index / 20);
const when = (t: number) => from + (to - from) * t;
const keys = (value: (length: number) => number) =>
  moments.map((t) => `${when(t).toFixed(4)}:${value(size(t)).toFixed(2)}`).join(" ");
const frames = moments
  .map((t, index) => {
    const at = `${(when(t) * 100).toFixed(1)}%`;
    const edge = index === 0 ? `0%, ${at}` : index === 20 ? `${at}, 100%` : at;
    return `${edge} { transform: ${turned(size(t))}; }`;
  })
  .join(" ");

const wide = +(longest * unit).toFixed(1);
const first = 62;
const second = 156;
const triangle = (length: number, moving: boolean) => {
  const end = +(length * unit).toFixed(1);
  const name = (value: string) => (moving ? ` ${value}` : "");
  return (
    `<path class="soft${name("long")}" d="M0 0H${end}V-${unit}Z"/>` +
    `<path class="trace side${name("long")}" d="M0 0H${end}"/>` +
    `<g class="${moving ? "tip" : "still"}"><path class="trace side" d="M0 0V-${unit}"/><circle class="mid" r="4"/></g>` +
    `<path class="line side${name("turned")}" ${moving ? "" : `transform="rotate(-45)" `}d="M0 0H${moving ? +(whole * unit).toFixed(1) : +(Math.SQRT2 * unit).toFixed(1)}"/>` +
    `<g class="${moving ? "tip" : "still"}"><circle class="ink" cy="-${unit}" r="8"/></g><circle class="ink" r="8"/>`
  );
};

/** Every write has the same size, so it turns a long stream less than a short one. */
export default {
  id: "stream-turn",
  lesson: "residual-connections",
  section: "Measure the effect of late blocks",
  after: 1,
  height: 222,
  seconds: 7,
  art:
    `<g transform="translate(8 ${first})"><g class="first">${triangle(1, false)}</g></g>` +
    `<text x="84" y="${first + 4}"><tspan class="big num">45°</tspan><tspan class="quiet" dx="10">branch </tspan><tspan class="num">1</tspan></text>` +
    `<g transform="translate(8 ${second})">${triangle(longest, true)}</g>` +
    `<text y="214"><tspan class="big num" data-unit="°" data-keys="${keys(degrees)}">6°</tspan><tspan class="quiet" dx="10">branch </tspan><tspan class="num" data-keys="${keys((length) => length * length)}">96</tspan></text>`,
  css: `
.explain-stream-turn {
  .side { stroke-width: 8; stroke-linecap: butt; }
  .still { transform: translateX(${unit}px); }
  .tip { transform: translateX(${wide}px); }
  .turned { transform: ${turned(longest)}; }
}
.explain-stream-turn[data-live] {
  .long { animation: stream-turn-long var(--loop) cubic-bezier(.3333, 0, .6667, 1) infinite; }
  .tip { animation: stream-turn-tip var(--loop) cubic-bezier(.3333, 0, .6667, 1) infinite; }
  .turned { animation: stream-turn-turned var(--loop) linear infinite; }
}
@keyframes stream-turn-long { 0%, ${from * 100}% { transform: scaleX(${(1 / longest).toFixed(5)}); } ${to * 100}%, 100% { transform: none; } }
@keyframes stream-turn-tip { 0%, ${from * 100}% { transform: translateX(${unit}px); } ${to * 100}%, 100% { transform: translateX(${wide}px); } }
@keyframes stream-turn-turned { ${frames} }`,
} satisfies Explainer;
