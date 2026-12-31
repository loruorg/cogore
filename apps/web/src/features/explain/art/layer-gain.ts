import type { Explainer } from "../explain";

const layers = 50;
const gains = [0.8, 1, 1.2];
const from = 0.06;
const to = 0.68;
const left = 64;
const right = 372;
const high = 60;
const gap = 12;
const thick = 9;

/** The numbers are the variance. The shape is as thick as the standard deviation, the size of the signal. */
const variance = (gain: number, layer: number) => gain ** layer;
const half = (gain: number, layer: number) =>
  Math.min(thick * Math.sqrt(variance(gain, layer)), high / 2);
/** Each lane starts with a short piece of the input, so the first picture shows three equal signals. */
const input = 12;
const x = (layer: number) => left + input + ((right - left - input) * layer) / layers;
const steps = Array.from({ length: layers + 1 }, (_, layer) => layer);
const shape = (gain: number, middle: number) => {
  const edge = (side: number) => (layer: number) =>
    `${x(layer).toFixed(1)} ${(middle + side * half(gain, layer)).toFixed(1)}`;
  const every = steps.filter((layer) => layer % 2 === 0);
  return `M${left} ${middle - thick}L${every.map(edge(-1)).join("L")}L${[...every].reverse().map(edge(1)).join("L")}L${left} ${middle + thick}Z`;
};
const keys = (gain: number, digits: number) =>
  steps
    .map(
      (layer) =>
        `${(from + ((to - from) * layer) / layers).toFixed(4)}:${variance(gain, layer).toFixed(digits)}`,
    )
    .join(" ");

const lanes = gains
  .map((gain, lane) => {
    const y = lane * (high + gap);
    const digits = gain < 1 ? 6 : 0;
    const value = variance(gain, layers).toLocaleString("en", {
      minimumFractionDigits: digits,
      maximumFractionDigits: digits,
    });
    return (
      `<text class="num" y="${y + high / 2 + 6}">${gain}</text>` +
      `<rect class="soft" x="${left}" y="${y}" width="${right - left}" height="${high}" rx="8"/>` +
      `<g clip-path="url(#layer-gain-lanes)"><path class="ink past" d="${shape(gain, y + high / 2)}"/></g>` +
      `<text class="num end" x="480" y="${y + high / 2 + 6}" data-digits="${digits}" data-keys="${keys(gain, digits || 1)}">${value}</text>`
    );
  })
  .join("");

/** The same signal through 50 layers with three gains: it dies, stays level or blows up. */
export default {
  id: "layer-gain",
  lesson: "initialization",
  section: "Each layer multiplies the variance",
  after: 4,
  height: 240,
  seconds: 7,
  art:
    `<defs><clipPath id="layer-gain-lanes">${gains.map((_, lane) => `<rect x="${left}" y="${lane * (high + gap)}" width="${right - left}" height="${high}" rx="8"/>`).join("")}</clipPath></defs>` +
    lanes +
    `<text class="quiet" y="236">gain</text><text x="${left}" y="236"><tspan class="num" data-keys="0:0 ${from}:0 ${to}:${layers}">${layers}</tspan><tspan class="quiet"> layers</tspan></text><text class="quiet end" x="480" y="236">variance</text>`,
  css: `
.explain-layer-gain[data-live] {
  .past { animation: layer-gain-past var(--loop) linear infinite; }
}
@keyframes layer-gain-past {
  0%, ${from * 100}% { clip-path: inset(-40px ${right - left - input}px -40px 0); }
  ${to * 100}%, 100% { clip-path: inset(-40px 0px -40px 0); }
}`,
} satisfies Explainer;
