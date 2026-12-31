import { heavy } from "../ease";
import type { Explainer } from "../explain";

/** Both vectors have length 5. Vector a lies flat and b turns away from it. */
const length = 5;
const reach = 165;
const near = Math.acos(24 / 25);
const right = Math.PI / 2;
const turns = [
  { from: 0.05, to: 0.31, start: near, end: right },
  { from: 0.42, to: 0.69, start: right, end: Math.PI - near },
] as const;

const angle = (at: number) => {
  let now: number = near;
  for (const { from, to, start, end } of turns)
    if (at >= from) now = start + (end - start) * heavy(Math.min(1, (at - from) / (to - from)));
  return now;
};
const samples = turns.flatMap(({ from, to }) =>
  Array.from({ length: 17 }, (_, step) => from + ((to - from) * step) / 16),
);
const frames = (name: string, draw: (angle: number) => string) =>
  `@keyframes dot-product-turn-${name} {${[0, ...samples, 1]
    .map((at) => `${+(at * 100).toFixed(2)}%{transform:${draw(angle(at))}}`)
    .join("")}}`;

// A value that rounds to zero is written as zero, so the count never shows a zero with a sign.
const dot = (at: number) => length * length * Math.cos(angle(at));
const keys = samples
  .map((at) => `${at.toFixed(4)}:${(Math.abs(dot(at)) < 0.5 ? 0 : dot(at)).toFixed(2)}`)
  .join(" ");

const degrees = (value: number) => +((-value * 180) / Math.PI).toFixed(2);
const x = (value: number, far = reach) => +(Math.cos(value) * far).toFixed(1);
const y = (value: number, far = reach) => +(-Math.sin(value) * far).toFixed(1);
const turn = (value: number) => `rotate(${degrees(value)}deg)`;
const shadow = (value: number) => `scaleX(${Math.cos(value).toFixed(3)})`;
const drop = (value: number) => `translateX(${x(value)}px) scaleY(${Math.sin(value).toFixed(3)})`;
// A value with a sign is wider, so it stands farther from the tip.
const ride = (value: number) =>
  `translate(${+(x(value, reach + 38) + Math.min(0, Math.cos(value)) * 8).toFixed(1)}px,${y(value, reach + 26)}px)`;
/** The name of b stays beside the middle of its arrow. */
const name = (value: number) =>
  `translate(${+(x(value, 88) - Math.sin(value) * 20).toFixed(1)}px,${+(y(value, 88) - Math.cos(value) * 20).toFixed(1)}px)`;

const arrow = (tone: string) =>
  `<path class="${tone}" d="M0 -5H134V-13Q134 -18 138.500 -15.500L162 -3Q168 0 162 3L138.500 15.500Q134 18 134 13V5H0Z"/>`;
const ghost = (value: number, name: string) =>
  `<g class="${name}"><g transform="rotate(${degrees(value)})">${arrow("soft")}</g>` +
  `<text class="num quiet center" x="${x(value, reach + 38)}" y="${y(value, reach + 26) + 6}">${Math.round(25 * Math.cos(value))}</text></g>`;
const last = Math.PI - near;

/** The dot product is the shadow of b on a, times the length of a. */
export default {
  id: "dot-product-turn",
  lesson: "vectors-and-similarity",
  section: "A dot product measures alignment and length",
  after: 3,
  height: 264,
  seconds: 7,
  art:
    `<g transform="translate(240 216)">${ghost(near, "one")}${ghost(right, "two")}` +
    `<rect class="ink shadow" y="26" width="${reach}" height="18" rx="4"/>` +
    `<path class="rule drop" d="M0 0V-${reach}"/>${arrow("mid")}` +
    `<g class="turn">${arrow("ink")}</g><circle class="ink" r="10"/>` +
    `<text class="quiet center" x="${reach + 18}" y="6">a</text>` +
    `<g class="name"><text class="center" y="5">b</text></g>` +
    `<g class="ride"><text class="big num center" y="11" data-keys="${keys}">−24</text></g></g>`,
  css: `
.explain-dot-product-turn {
  .turn { transform: ${turn(last)}; }
  .shadow { transform: ${shadow(last)}; }
  .drop { transform: ${drop(last)}; }
  .ride { transform: ${ride(last)}; }
  .name { transform: ${name(last)}; }
}
.explain-dot-product-turn[data-live] {
  .turn { animation: dot-product-turn-turn var(--loop) linear infinite; }
  .shadow { animation: dot-product-turn-shadow var(--loop) linear infinite; }
  .drop { animation: dot-product-turn-drop var(--loop) linear infinite; }
  .ride { animation: dot-product-turn-ride var(--loop) linear infinite; }
  .name { animation: dot-product-turn-name var(--loop) linear infinite; }
  .one { animation: dot-product-turn-one var(--loop) linear infinite; }
  .two { animation: dot-product-turn-two var(--loop) linear infinite; }
}
${frames("turn", turn)}
${frames("shadow", shadow)}
${frames("drop", drop)}
${frames("ride", ride)}
${frames("name", name)}
@keyframes dot-product-turn-one { 0%, 17% { opacity: 0; } 24%, 100% { opacity: 1; } }
@keyframes dot-product-turn-two { 0%, 54% { opacity: 0; } 61%, 100% { opacity: 1; } }`,
} satisfies Explainer;
