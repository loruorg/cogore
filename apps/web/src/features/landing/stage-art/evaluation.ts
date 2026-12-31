import { block, cell, ease, film, line, round, times } from "./kit";

const { part, picture } = film("evaluation", 5.4);
/** The ranges are between the two rows, one over the other, so their overlap is plain. */
const scores = [
  { y: 28, columns: 6, range: 124 },
  { y: 180, columns: 8, range: 156 },
] as const;
/** Half of the error range as more answers come in. The ranges part in the third step. */
const ranges = [92, 64, 40, 28] as const;
const last = ranges[3];
const beat = (index: number) => 0.55 + index * 0.75;
const known = beat(2) + 0.6;
const reset = 4.6;

const shrink = (value: (half: number) => number) =>
  [
    ...ranges.slice(1).flatMap((half, index) => [
      [beat(index), `transform:scaleX(${round(value(ranges[index] ?? 0))})`, ease.move],
      [beat(index) + 0.5, `transform:scaleX(${round(value(half))})`],
    ]),
    [reset, `transform:scaleX(${round(value(last))})`, ease.move],
    [reset + 0.6, `transform:scaleX(${round(value(ranges[0]))})`],
  ] as [number, string, string?][];
const slide = (sign: number) =>
  [
    ...ranges.slice(1).flatMap((half, index) => [
      [beat(index), `transform:translateX(${sign * ((ranges[index] ?? 0) - last)}px)`, ease.move],
      [beat(index) + 0.5, `transform:translateX(${sign * (half - last)}px)`],
    ]),
    [reset, "transform:translateX(0)", ease.move],
    [reset + 0.6, `transform:translateX(${sign * (ranges[0] - last)}px)`],
  ] as [number, string, string?][];

const range = (x: number, y: number) =>
  `<rect class="ink" x="${x - last}" y="${y - 3.5}" width="${2 * last}" height="7" ${part(shrink((half) => half / last))}/>` +
  line(`M${x - last} ${y - 9}v18`, 7, "look", part(slide(-1))) +
  line(`M${x + last} ${y - 9}v18`, 7, "look", part(slide(1))) +
  `<circle class="ink" cx="${x}" cy="${y}" r="9"/>`;

/** Two scores with their error ranges. The gap is real only when the ranges part. */
export const evaluation = picture(
  scores
    .map(
      ({ y, columns, range: level }, row) =>
        times(columns, (column) =>
          times(2, (line) => {
            const place = [44 + column * cell, y + line * cell] as const;
            const from = known + column * 0.05;
            return (
              block(...place, "mid") +
              (row
                ? block(
                    ...place,
                    "ink",
                    part([
                      [from, "opacity:0"],
                      [from + 0.2, "opacity:1"],
                      [reset, "opacity:1"],
                      [reset + 0.4, "opacity:0"],
                    ]),
                  )
                : "")
            );
          }).join(""),
        ).join("") + range(40 + columns * cell, level),
    )
    .join(""),
);
