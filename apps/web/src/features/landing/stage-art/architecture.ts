import { block, cell, ease, film, line, times, to } from "./kit";

const { part, picture } = film("architecture", 5.4);
const y = 208;
const last = 7;
const at = (token: number) => 64 + token * cell;
const shift = 4.55;

/** How much the last token reads from each token before it. */
const weights: Record<number, number> = { 6: 0.3, 5: 0.12, 3: 1, 1: 0.5, 0: 0.06 };
const looks = Object.entries(weights)
  .map(([token, weight]) => ({ token: Number(token), weight }))
  .sort((a, b) => b.token - a.token);

const arcs = looks.map(({ token, weight }, index) => {
  const from = at(last) + 16;
  const end = at(token) + 16;
  const peak = y - 10 - (26 + (from - end) * 0.5) / 0.75;
  const start = 0.3 + index * 0.17;
  return line(
    `M${from} ${y - 10}C${from} ${peak} ${end} ${peak} ${end} ${y - 10}`,
    2.5 + 11 * weight,
    "look",
    `pathLength="1" ${part([
      [start, "stroke-dashoffset:1.1;opacity:0", "step-end"],
      [start + 0.01, "stroke-dashoffset:1.1;opacity:1", ease.move],
      [start + 0.62, "stroke-dashoffset:0;opacity:1"],
      [shift - 0.4, "stroke-dashoffset:0;opacity:1", ease.move],
      [shift - 0.02, "stroke-dashoffset:1.1;opacity:1", "step-end"],
      [shift, "stroke-dashoffset:1.1;opacity:0"],
    ])}`,
  );
});

/** The row moves on by one token, so the new token is the last one of the next loop. */
const row = part([
  [shift, to(0, 0), ease.move],
  [shift + 0.6, to(-cell, 0)],
]);
const read = (token: number) => {
  const index = looks.findIndex((look) => look.token === token);
  const start = 0.3 + index * 0.17 + 0.5;
  const strength = Math.min(1, 0.15 + (weights[token] ?? 0));
  return index < 0
    ? ""
    : block(
        at(token),
        y,
        "ink",
        part(
          [
            [start, "opacity:0", ease.out],
            [start + 0.3, `opacity:${strength}`],
            [shift - 0.4, `opacity:${strength}`],
            [shift, "opacity:0"],
          ],
          `opacity:${strength}`,
        ),
      );
};

/** The last token looks back at the ones before it, at some more than at others. Then the next
 * token follows. */
export const architecture = picture(
  arcs.join("") +
    `<g ${row}>${times(
      last + 1,
      (token) =>
        (token === 0
          ? `<g ${part([
              [shift, "opacity:1"],
              [shift + 0.4, "opacity:0"],
            ])}>${block(at(0), y, "mid")}</g>`
          : block(at(token), y, "mid")) + read(token),
    ).join("")}${block(
      at(last),
      y,
      "ink",
      part([
        [shift, "opacity:1"],
        [shift + 0.5, "opacity:0"],
      ]),
    )}${block(
      at(last + 1),
      y,
      "ink",
      part([
        [1.85, to(-cell, 0, "scale(.9)"), ease.pop],
        [2.35, to(0, 0, "scale(1)")],
      ]),
    )}</g>`,
);
