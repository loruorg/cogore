import { block, cell, ease, film, line, times, to } from "./kit";

const { part, picture } = film("data", 5.6);
const top = 204;
const sieve = 122;
/** The pile sinks by one row, so the next loop fills a row again. */
const sink = 4.9;

/** The columns in the order in which their pages fall. The angle is the angle of the page. */
const order = [3, 8, 1, 6, 10, 4, 0, 9, 2, 7, 11, 5];
/** Pages that are still in the air in the still. */
const air: Record<number, readonly [y: number, angle: number]> = {
  7: [-176, 24],
  9: [-138, -34],
  11: [-88, 0],
};
const good = order.map((column, index) => {
  const from = 0.15 + index * 0.27;
  const angle = (index % 2 ? -1 : 1) * (24 + ((index * 17) % 40));
  const still = air[column];
  return block(
    4 + column * cell,
    top,
    "ink",
    part(
      [
        [from, to(0, -250, `rotate(${angle}deg)`), ease.fall],
        [from + 0.5, to(0, -90, "rotate(0deg)"), "cubic-bezier(.333,.293,.667,.626)"],
        [from + 0.64, to(0, 0, "rotate(0deg)"), ease.out],
        [from + 0.72, to(0, -6, "rotate(0deg)"), ease.fall],
        [from + 0.82, to(0, 0, "rotate(0deg)")],
      ],
      still && to(0, still[0], `rotate(${still[1]}deg)`),
    ),
  );
});

/** Empty pages. They are too wide for the sieve, so they jump on it and roll away. */
const bad = (
  [
    [98, -1, 0.75, 12],
    [286, 1, 1.75, -9],
    [170, -1, 2.95, 20],
  ] as const
).map(([x, side, from, angle], index) => {
  const roll = (distance: number, height: number, turn: number) =>
    to(side * distance, height, `rotate(${side * turn}deg)`);
  return block(
    x,
    sieve - 48,
    "empty",
    part(
      [
        [from, roll(0, -130, -50), ease.fall],
        [from + 0.42, roll(4, 0, 6), ease.out],
        [from + 0.6, roll(26, -22, 48), ease.fall],
        [from + 0.78, roll(48, 0, 90), ease.out],
        [from + 0.88, roll(62, -9, 116), ease.fall],
        [from + 0.98, roll(88, 0, 180), "linear"],
        [from + 1.9, roll(360, 0, 720)],
      ],
      index === 2 ? to(0, -54, `rotate(${angle}deg)`) : `transform:rotate(${angle}deg)`,
    ),
    42,
  );
});

/** Pages fall on a sieve. The good ones go through and pile up, the empty ones roll off. */
export const data = picture(
  `<g ${part([
    [sink, to(0, 0), ease.move],
    [sink + 0.55, to(0, cell)],
  ])}>${times(2, (row) => times(12, (column) => block(4 + column * cell, top + (row + 1) * cell)).join("")).join("")}${good.join("")}</g>` +
    line(times(13, (pin) => `M${pin * cell} ${sieve}v20`).join(""), 7, "line") +
    bad.join(""),
);
