import { block, cell, ease, film, line, round, times, to } from "./kit";

const { part, picture } = film("optimization", 5.6);
const heights = [5, 4, 4, 3, 2, 2, 1, 2, 3, 3, 4, 4];
const surface = (column: number) => 284 - (heights[column] ?? 0) * cell;
/** The columns where the ball lands. The third step is too long, so the loss goes up once. */
const steps = [0, 2, 4, 8, 5, 6];
const center = (column: number) => [20 + column * cell, surface(column) - 17] as const;
const start = 0.45;
const beat = 0.5;
const flight = 0.4;
const found = start + (steps.length - 2) * beat + flight;
const back = 4.7;

const goal = center(6);
const spot = (column: number, dy = 0, more = "scale(1)") => {
  const [x, y] = center(column);
  return to(x - goal[0], y - goal[1] + dy, more);
};
const ball = `<circle class="ink" cx="${goal[0]}" cy="${goal[1]}" r="16" ${part([
  [0, spot(0, -90), ease.fall],
  [0.3, spot(0)],
  ...steps.slice(1).flatMap((column, index) => {
    const from = steps[index] ?? 0;
    const at = start + index * beat;
    const [x0, y0] = center(from);
    const [x1, y1] = center(column);
    const rise = 30 + Math.abs(column - from) * 9;
    const peak = Math.min(y0, y1) - rise;
    // The time up and down follows from the height of each side.
    const up = Math.sqrt(y0 - peak);
    const top = up / (up + Math.sqrt(y1 - peak));
    const middle = to(x0 + (x1 - x0) * top - goal[0], peak - goal[1], "scale(1)");
    return [
      [at, spot(from), "cubic-bezier(.333,.667,.667,1)"],
      [at + flight * top, middle, ease.fall],
      [at + flight, spot(column, 2, "scale(1.12,.84)"), ease.out],
    ] as const;
  }),
  [found + 0.16, spot(6)],
  // It jumps out of the picture and falls in again at the start.
  [back, spot(6), ease.out],
  [back + 0.12, spot(6, 3, "scale(1.14,.8)"), "cubic-bezier(.333,.667,.667,1)"],
  [back + 0.6, spot(6, -270), "step-end"],
  [back + 0.61, spot(0, -90)],
])}/>`;

/** The loss after each step, as one smooth line. The dot stays at its end. */
const points = steps.map(
  (column, index) => [288 + index * 30, 100 - ((heights[column] ?? 0) - 1) * 17] as const,
);
const bends = points.slice(1).map((end, index) => {
  const from = points[index] ?? end;
  const before = points[index - 1] ?? from;
  const after = points[index + 2] ?? end;
  const handle = (a: readonly [number, number], b: readonly [number, number]) =>
    [(b[0] - a[0]) / 6, (b[1] - a[1]) / 6] as const;
  const [x1, y1] = handle(before, end);
  const [x2, y2] = handle(from, after);
  return [from, [from[0] + x1, from[1] + y1], [end[0] - x2, end[1] - y2], end] as const;
});
const curve = `M${points[0]?.join(" ")}${bends
  .map(([, a, b, end]) => `C${[...a, ...b, ...end].map(round).join(" ")}`)
  .join("")}`;
const lengths = bends.map((bend) => {
  const place = (t: number) =>
    [0, 1].map((axis) =>
      [1, 3, 3, 1].reduce(
        (sum, factor, power) =>
          sum + factor * (1 - t) ** (3 - power) * t ** power * (bend[power]?.[axis] ?? 0),
        0,
      ),
    );
  return times(32, (step) => {
    const [x = 0, y = 0] = place(step / 32);
    const [nextX = 0, nextY = 0] = place((step + 1) / 32);
    return Math.hypot(nextX - x, nextY - y);
  }).reduce((sum, length) => sum + length, 0);
});
const whole = lengths.reduce((sum, length) => sum + length, 0);
/** The share of the line that is drawn after a number of steps. */
const share = (count: number) =>
  lengths.slice(0, count).reduce((sum, length) => sum + length, 0) / whole;
const drawn = (value: (share: number) => string) =>
  steps.slice(1).flatMap(
    (_, index) =>
      [
        [start + index * beat + 0.08, value(share(index)), ease.move],
        [start + index * beat + flight, value(share(index + 1))],
      ] as const,
  );

/** The ball jumps down a landscape of text until it lies at the lowest point. */
export const optimization = picture(
  heights
    .map((height, column) =>
      times(height, (row) => block(4 + column * cell, 244 - row * cell, "ground")).join(""),
    )
    .join("") +
    `<g ${part([
      [back, "opacity:1"],
      [back + 0.35, "opacity:0"],
      [5.55, "opacity:0"],
      [5.6, "opacity:1"],
    ])}>${line(
      curve,
      7,
      "look",
      `pathLength="1" ${part(drawn((done) => `stroke-dashoffset:${round(1.001 - done)}`))}`,
    )}<circle class="ink" r="9" ${part(
      drawn((done) => `offset-distance:${round(100 * done)}%`),
      `offset-path:path('${curve}');offset-distance:100%`,
    )}/></g>` +
    ball,
);
