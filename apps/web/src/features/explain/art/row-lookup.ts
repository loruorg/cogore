import type { Explainer } from "../explain";

const cell = 22;
const table = 166;
const output = 480 - 6 * cell;
/** Three rows around each ID. The other rows of the table stay out of the picture. */
const rows = [70, 71, 72, 507, 508, 509].map((id, i) => ({ id, y: i * 30 + (i > 2 ? 38 : 0) }));
const strip = (x: number, y: number, tones: string) =>
  [...tones]
    .map(
      (tone, i) =>
        `<rect class="${["soft", "mid", "ink"][Number(tone)]}" x="${x + i * cell + 1}" y="${y}" width="${cell - 2}" height="24" rx="5"/>`,
    )
    .join("");

/** The two tokens in the order of the text. The tones stand for the values of their rows. */
const tokens = [
  { word: "port", id: 71, slot: 76, start: 5, tones: "201221" },
  { word: "9", id: 508, slot: 112, start: 36, tones: "122012" },
].map((token) => {
  const row = rows.find(({ id }) => id === token.id);
  if (!row) throw new Error(`Row ${token.id} is missing from the table`);
  return { ...token, y: row.y };
});

/** An ID is a row index: it goes to its row, and a copy of that row leaves the table. */
export default {
  id: "row-lookup",
  lesson: "tokens-to-logits",
  section: "An ID selects a row",
  after: 1,
  height: 212,
  seconds: 7,
  art:
    rows
      .map(
        ({ id, y }) =>
          strip(table, y, "000000") +
          `<text class="num quiet center" x="126" y="${y + 18}">${id}</text>`,
      )
      .join("") +
    [97, 106, 115].map((y) => `<circle class="mid" cx="232" cy="${y}" r="2.5"/>`).join("") +
    tokens
      .map(
        ({ word, id, slot, y, tones }) =>
          `<g class="hit t${id}">${strip(table, y, tones)}</g>` +
          `<g class="copy t${id}">${strip(output, slot, tones)}</g>` +
          `<g class="mark t${id}"><rect class="ink" x="98" y="${y - 4}" width="56" height="32" rx="9"/><text class="num on-ink center" x="126" y="${y + 18}">${id}</text></g>` +
          `<rect class="soft" y="${slot - 4}" width="60" height="32" rx="9"/><text class="center" x="30" y="${slot + 18}">${word}</text>`,
      )
      .join(""),
  css:
    `.explain-row-lookup[data-live] {${tokens
      .map(({ id }) =>
        ["mark", "hit", "copy"]
          .map(
            (part) =>
              `.${part}.t${id} { animation: row-lookup-${part}-${id} var(--loop) var(--ease-in-out) infinite; }`,
          )
          .join(" "),
      )
      .join(" ")}}` +
    tokens
      .map(
        ({ id, slot, y, start }) => `
@keyframes row-lookup-mark-${id} {
  0%, ${start}% { transform: translate(-96px, ${slot - y}px); }
  ${start + 13}%, 100% { transform: none; }
}
@keyframes row-lookup-hit-${id} {
  0%, ${start + 12}% { opacity: 0; }
  ${start + 16}%, 100% { opacity: 1; }
}
@keyframes row-lookup-copy-${id} {
  0%, ${start + 17.9}% { transform: translate(${table - output}px, ${y - slot}px); opacity: 0; }
  ${start + 18}% { transform: translate(${table - output}px, ${y - slot}px); opacity: 1; }
  ${start + 28}% { transform: translateY(${y - slot}px); }
  ${start + 34}%, 100% { transform: none; opacity: 1; }
}`,
      )
      .join(""),
} satisfies Explainer;
