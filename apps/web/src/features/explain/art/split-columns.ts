import type { Explainer } from "../explain";

const ranks = 4;
const features = 12_288;
const part = 102;
const gap = (480 - ranks * part) / (ranks - 1);
const joined = (480 - ranks * part) / 2;
const top = 62;
const high = 84;
const low = 172;
const bar = 40;
const count = (value: number) => value.toLocaleString("en");

/** The place of a part when it stands alone and when it stands beside the others. */
const parts = Array.from({ length: ranks }, (_, rank) => ({
  alone: rank * (part + gap),
  together: joined + rank * part,
}));
const input = (480 - part) / 2;
const middle = top + (high - bar) / 2;
/** One whole matrix with its letter and its count of features. */
const whole = (kind: string, text: string, name: string, y: number, height: number) =>
  `<g class="${name}"><rect class="${kind}" x="${joined}" y="${y}" width="${ranks * part}" height="${height}" rx="10"/><text class="num ${text}" x="${joined + 16}" y="${y + height / 2 + 7}">${name.toUpperCase()}</text><text class="num center ${text}" x="240" y="${y + height / 2 + 7}">${count(features)}</text></g>`;

/** Each rank multiplies the same input by its own columns. The outputs stand side by side. */
export default {
  id: "split-columns",
  lesson: "tensor-parallelism",
  section: "Split the output features first",
  after: 2,
  height: low + bar,
  seconds: 7.5,
  art:
    parts
      .map(
        ({ together }, rank) =>
          `<rect class="ink data d${rank}" x="${together + 1}" y="${low}" width="${part - 2}" height="${bar}" rx="10"/>`,
      )
      .join("") +
    parts
      .map(
        ({ alone }, rank) =>
          `<g class="x${rank}"><rect class="ink" x="${alone}" width="${part}" height="${bar}" rx="10"/><text class="num on-ink center" x="${alone + part / 2}" y="27">X</text></g>`,
      )
      .join("") +
    parts
      .map(
        ({ alone }, rank) =>
          `<g class="part p${rank}"><rect class="soft" x="${alone}" y="${top}" width="${part}" height="${high}" rx="10"/><text class="num center third" x="${alone + part / 2}" y="${top + high / 2 + 7}">${count(features / ranks)}</text></g>`,
      )
      .join("") +
    whole("soft", "", "w", top, high) +
    whole("ink", "on-ink", "y", low, bar),
  css: `
.explain-split-columns :is(.w, .data) { opacity: 0; }
.explain-split-columns[data-live] {
  ${parts.map((_, rank) => `.d${rank} { animation: split-columns-data${rank} var(--loop) var(--ease-in-out) infinite; } .p${rank} { animation: split-columns-part${rank} var(--loop) var(--ease-in-out) infinite; } .x${rank} { animation: split-columns-input${rank} var(--loop) var(--ease-in-out) infinite; }`).join("\n  ")}
  .w { animation: split-columns-w var(--loop) linear infinite; }
  .y { animation: split-columns-y var(--loop) linear infinite; }
  .third { animation: split-columns-third var(--loop) linear infinite; }
}
${parts
  .map(
    ({ alone, together }, rank) => `@keyframes split-columns-part${rank} {
  0%, 7% { transform: translateX(${together - alone}px); }
  20%, 100% { transform: none; }
}
@keyframes split-columns-input${rank} {
  0%, 7% { transform: translateX(${input - alone}px); }
  20%, 100% { transform: none; }
}
@keyframes split-columns-data${rank} {
  0%, 25% { transform: translate(${alone - together}px, -${low}px); opacity: 0; }
  25.1% { transform: translate(${alone - together}px, -${low}px); opacity: 1; }
  37% { transform: translate(${alone - together}px, ${middle - low}px); opacity: 1; }
  37.1%, 41.9% { transform: translate(${alone - together}px, ${middle - low}px); opacity: 0; }
  42% { transform: translate(${alone - together}px, ${middle - low}px); opacity: 1; }
  54%, 58% { transform: translateX(${alone - together}px); opacity: 1; }
  70% { transform: none; opacity: 1; }
  70.1%, 100% { transform: none; opacity: 0; }
}`,
  )
  .join("\n")}
@keyframes split-columns-w { 0%, 7% { opacity: 1; } 7.1%, 100% { opacity: 0; } }
@keyframes split-columns-third { 0%, 12% { opacity: 0; } 18%, 100% { opacity: 1; } }
@keyframes split-columns-y { 0%, 70% { opacity: 0; } 70.1%, 100% { opacity: 1; } }`,
} satisfies Explainer;
