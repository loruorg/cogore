import { diagram, label } from "../kit/diagram";
import { percent } from "../kit/format";
import { access } from "./model";
export const slot = (word: number) => 5 + Math.floor((word % 32) / 8) * 79 + (word % 8) * 9;
export function view(stride: number, offset: number, print = false) {
  const { words, sectors, bytes, efficiency } = access(stride, offset);
  let art =
    label(0, 15, "First word", "start") +
    label(320, 15, "32 lanes × 4 B", "end", "var(--silk-muted)");
  const handle = 19 + offset * 40;
  art += `<path d="M${handle} 45L${slot(offset) + 4} 69" stroke="var(--silk)" stroke-width="2"/>`;
  for (let i = 0; i < 8; i++) {
    const x = 19 + i * 40;
    if (offset === i) art += `<circle data-travel="offset" cx="${x}" cy="40" r="14"/>`;
    art += label(x, 45, i, "middle", offset === i ? "var(--mask)" : "var(--silk)");
  }
  for (let s = 0; s < 32; s++) {
    const x = slot(s * 8),
      y = 70 + Math.floor(s / 4) * 16;
    const active = sectors.has(s);
    art += `<rect x="${x - 3}" y="${y - 2}" width="77" height="15" rx="3" fill="var(--silk)" opacity="${active ? 0.23 : 0.05}"/>`;
    for (let j = 0; j < 8; j++) {
      const word = s * 8 + j,
        used = words.includes(word);
      art += `<rect x="${slot(word)}" y="${y}" width="7" height="11" rx="1" fill="${used ? "var(--silk)" : "var(--mask-raised)"}"/>`;
    }
  }
  art +=
    label(1, 216, "8 words per sector", "start", "var(--silk-muted)") +
    label(318, 216, "32 B", "end");
  return diagram(
    "coalesced-access",
    art,
    `Lane zero starts at word ${offset}. ${sectors.size} sectors carry 128 useful bytes.`,
    [
      ["Transactions", String(sectors.size)],
      ["Read", `${bytes} B`],
      ["Useful", percent(efficiency, 1)],
    ],
    stride > 1
      ? "Each solid word is one load. Reduce the stride so more lanes use the same sector."
      : offset
        ? "One word crosses the last sector boundary. Align the first word to save 32 B."
        : "All 128 bytes are useful. Shift by one word to see the extra transaction.",
    sectors.size === 4,
    print
      ? "Each group of eight words is one aligned sector. At stride 1, an offset of one word puts the last load in a fifth sector. At stride 8, the warp reads 32 sectors for the same 128 bytes."
      : "",
  );
}
export const still = () => view(1, 1, true);
