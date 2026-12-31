import type { Explainer } from "../explain";

const first = 0.4;
const each = 0.02;
const tokens = 10;
const total = first + (tokens - 1) * each;
const gap = 4;
const scale = (480 + gap) / total;
const top = 26;
const high = 72;
const from = 0.05;
const to = 0.67;
/** The progress of the loop at a time of the request. */
const at = (time: number) => from + ((to - from) * time) / total;
const percent = (progress: number) => `${(progress * 100).toFixed(2)}%`;
const ends = Array.from({ length: tokens }, (_, i) => first + i * each);

const box = (start: number, end: number, round: number) =>
  `<rect x="${(start * scale).toFixed(2)}" y="${top}" width="${((end - start) * scale - gap).toFixed(2)}" height="${high}" rx="${round}"/>`;
const band =
  box(0, first, 10) +
  ends
    .slice(1)
    .map((end) => box(end - each, end, 5))
    .join("");
const keys = ends
  .flatMap((end, i) => [`${(at(end) - 0.0001).toFixed(4)}:${i}`, `${at(end).toFixed(4)}:${i + 1}`])
  .join(" ");

/** Prefill is one long pass for the first token. Decode gives one token for each short step. */
export default {
  id: "request-timeline",
  lesson: "prefill-and-decode",
  section: "One request, two workloads",
  height: 184,
  seconds: 7,
  art:
    `<defs><clipPath id="request-timeline-past"><rect class="past" y="${top}" width="480" height="${high}"/></clipPath></defs>` +
    `<g class="soft">${band}</g><g class="ink" clip-path="url(#request-timeline-past)">${band}</g>` +
    ends
      .map(
        (end, i) =>
          `<circle class="ink k${i}" cx="${((end - each / 2) * scale - gap / 2).toFixed(2)}" cy="${top + high + 18}" r="6.5"/>`,
      )
      .join("") +
    `<text y="14"><tspan class="quiet">TTFT </tspan><tspan class="num">${first} s</tspan></text>` +
    `<text x="${(first * scale).toFixed(2)}" y="14"><tspan class="quiet">TPOT </tspan><tspan class="num">${each * 1000} ms</tspan></text>` +
    `<text class="big num" y="181" data-digits="2" data-unit=" s" data-keys="${from}:0 ${to}:${total} 1:${total}">${total.toFixed(2)} s</text>` +
    `<text class="end" x="480" y="180"><tspan class="num" data-keys="0:0 ${keys} 1:${tokens}">${tokens}</tspan><tspan class="quiet"> output tokens</tspan></text>`,
  css: `
.explain-request-timeline g:is(.soft, .ink) rect { fill: inherit; }
.explain-request-timeline circle { transform-box: fill-box; transform-origin: center; }
.explain-request-timeline[data-live] {
  .past { animation: request-timeline-past var(--loop) linear infinite; }
  ${ends.map((_, i) => `.k${i} { animation: request-timeline-${i} var(--loop) var(--ease-out) infinite; }`).join("\n  ")}
}
@keyframes request-timeline-past {
  0%, ${percent(from)} { transform: scaleX(0); }
  ${percent(to)}, 100% { transform: none; }
}
${ends
  .map(
    (end, i) =>
      `@keyframes request-timeline-${i} { 0%, ${percent(at(end))} { transform: translateY(-20px) scale(0); } ${percent(at(end) + 0.03)}, 100% { transform: none; } }`,
  )
  .join("\n")}`,
} satisfies Explainer;
