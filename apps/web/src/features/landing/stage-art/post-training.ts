import { block, cell, ease, film, line, times, to, tray } from "./kit";

const { part, picture } = film("post-training", 5.6);
const model = [40, 160] as const;
const answers = [
  { y: 52, tokens: 6 },
  { y: 180, tokens: 4 },
] as const;
const x = 200;
const chosen = 1.95;
const back = 4.7;

const answer = (y: number, tokens: number, lost: boolean) =>
  `<g ${part(
    lost
      ? [
          [chosen, "opacity:1", ease.out],
          [chosen + 0.4, "opacity:.32"],
          [back + 0.4, "opacity:.32"],
          [back + 0.7, "opacity:1"],
        ]
      : [
          [chosen, "transform:scale(1)", ease.out],
          [chosen + 0.14, "transform:scale(1.05)", ease.move],
          [chosen + 0.4, "transform:scale(1)"],
        ],
    lost ? "opacity:.32" : "",
  )}>${tray(x, y, tokens, 1)}${times(tokens, (token) => {
    const from = 0.45 + token * 0.18;
    return block(
      x + 8 + token * cell,
      y + 8,
      "ink",
      part([
        [from, "transform:scale(.4);opacity:0", ease.pop],
        [from + 0.22, "transform:scale(1);opacity:1"],
        [back, "transform:scale(1);opacity:1", ease.move],
        [back + 0.35, "transform:scale(.4);opacity:0"],
      ]),
    );
  }).join("")}</g>`;

const link = (d: string, more: string) => line(d, 10, "line soft-line", `pathLength="1" ${more}`);

/** The model writes two answers. One is chosen, and the model moves to it. */
export const postTraining = picture(
  answers
    .map(({ y }) =>
      link(
        `M128 140C168 140 160 ${y + 24} ${x} ${y + 24}`,
        part(
          [
            [0.05, "stroke-dashoffset:1.1;opacity:1", ease.move],
            [0.45, "stroke-dashoffset:0;opacity:1"],
            [chosen + 0.1, "stroke-dashoffset:0;opacity:1", ease.out],
            [chosen + 0.35, "stroke-dashoffset:0;opacity:0"],
            [5.5, "stroke-dashoffset:0;opacity:0"],
            [5.52, "stroke-dashoffset:1.1;opacity:0"],
            [5.56, "stroke-dashoffset:1.1;opacity:1"],
          ],
          "opacity:0",
        ),
      ),
    )
    .join("") +
    link(
      `M${x} 204H128`,
      part([
        [chosen + 0.5, "stroke-dashoffset:1.1;opacity:0"],
        [chosen + 0.52, "stroke-dashoffset:1.1;opacity:1", ease.move],
        [chosen + 0.95, "stroke-dashoffset:0;opacity:1"],
        [back, "stroke-dashoffset:0;opacity:1"],
        [back + 0.25, "stroke-dashoffset:0;opacity:0"],
      ]),
    ) +
    answers.map(({ y, tokens }, index) => answer(y, tokens, index === 0)).join("") +
    `<g ${part([
      [0, to(0, -64)],
      [chosen + 0.3, to(0, -64), ease.land],
      [chosen + 0.95, to(0, 0)],
      [back + 0.1, to(0, 0), ease.move],
      [back + 0.7, to(0, -64)],
    ])}>${tray(...model, 2, 2)}${times(4, (index) =>
      block(model[0] + 8 + (index % 2) * cell, model[1] + 8 + Math.floor(index / 2) * cell),
    ).join("")}</g>` +
    line(
      "M398 206l14 14 26-32",
      11,
      "tick",
      `pathLength="1" ${part([
        [chosen, "stroke-dashoffset:1.1;opacity:0"],
        [chosen + 0.02, "stroke-dashoffset:1.1;opacity:1", ease.out],
        [chosen + 0.4, "stroke-dashoffset:0;opacity:1"],
        [back, "stroke-dashoffset:0;opacity:1"],
        [back + 0.25, "stroke-dashoffset:0;opacity:0"],
      ])}`,
    ),
);
