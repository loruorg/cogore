import { block, ease, film, line, round, times, to } from "./kit";

const { part, picture } = film("tokens", 5.2);
const y = 48;
const height = 76;
const floor = 196;
/** The advance of a letter in the code font at 44 px. */
const letter = 26.4;

const pieces = (
  [
    ["pre", 30, 112],
    ["train", 156, 168],
    ["ing", 338, 112],
  ] as const
).map(([text, x, width], index) => {
  /** The way to the place where the letters of the whole word touch. */
  const joined = index === 1 ? 0 : (index ? -1 : 1) * round(14 + (280 - 8 * letter) / 2);
  const keys = [
    [1.05, to(joined, 0), ease.pop],
    [1.6, to(0, 0)],
    [4.4, to(0, 0), ease.move],
    [4.95, to(joined, 0)],
  ] as const;
  return { text, x, width, joined, keys, middle: x + width / 2 };
});
const [, middle] = pieces;
const seams = [(middle?.middle ?? 0) - 2.5 * letter, (middle?.middle ?? 0) + 2.5 * letter] as const;

/** One word, two cuts and three tokens. Each token is one block for the model. */
export const tokens = picture(
  pieces
    .map(({ middle: x }, index) => {
      const from = 1.75 + index * 0.14;
      return (
        line(
          `M${x} ${y + height}V${floor}`,
          10,
          "line soft-line",
          `pathLength="1" ${part([
            [1.35, "stroke-dashoffset:1.1;opacity:0", "step-end"],
            [1.36, "stroke-dashoffset:1.1;opacity:1", ease.move],
            [1.7, "stroke-dashoffset:0;opacity:1"],
            [4.15, "stroke-dashoffset:0;opacity:1", ease.move],
            [4.4, "stroke-dashoffset:1.1;opacity:1", "step-end"],
            [4.41, "stroke-dashoffset:1.1;opacity:0"],
          ])}`,
        ) +
        block(x - 20, floor, "soft", "", 40) +
        block(
          x - 16,
          floor + 4,
          "ink",
          part([
            [from, `${to(0, -108)};opacity:0`, "step-end"],
            [from + 0.01, `${to(0, -108)};opacity:1`, ease.fall],
            [from + 0.4, `${to(0, 0)};opacity:1`, ease.out],
            [from + 0.52, to(0, -9), ease.fall],
            [from + 0.64, to(0, 0)],
            [4.2 + index * 0.05, to(0, 0), ease.fall],
            [4.55 + index * 0.05, to(0, 90)],
          ]),
        )
      );
    })
    .join("") +
    pieces
      .map(
        ({ x, width, keys }) =>
          `<rect class="ink" x="${x}" y="${y}" width="${width}" height="${height}" rx="16" ${part(keys)}/>`,
      )
      .join("") +
    pieces
      .map(
        ({ text, middle: x, keys }) =>
          `<text x="${x}" y="${y + height / 2 + 13}" ${part(keys)}>${text}</text>`,
      )
      .join("") +
    times(2, (index) =>
      line(
        `M${round(seams[index] ?? 0)} ${y - 6}v${height + 12}`,
        3,
        "cut",
        `pathLength="1" ${part(
          [
            [0.5 + index * 0.26, "stroke-dashoffset:1.1;opacity:1", ease.move],
            [0.7 + index * 0.26, "stroke-dashoffset:0;opacity:1"],
            [1.05, "stroke-dashoffset:0;opacity:1", "step-end"],
            [1.06, "stroke-dashoffset:0;opacity:0"],
          ],
          "opacity:0",
        )}`,
      ),
    ).join(""),
);
