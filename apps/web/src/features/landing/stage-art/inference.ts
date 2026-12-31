import { block, cell, ease, film, times, to, tray } from "./kit";

const { part, picture } = film("inference", 5.8);
const left = 112;
const laneY = (lane: number) => 26 + lane * 60;
const waitY = (place: number) => laneY(place) + 8;
const wait = 44;
const beat = (step: number) => 0.3 + step * 0.4;
const reset = 4.7;

/** The length of the first request in each lane. The next request takes the rest of the eight. */
const lanes = [8, 3, 5, 6];
/** The lanes in the order in which their first request ends. */
const free = lanes
  .map((length, lane) => ({ length, lane }))
  .filter(({ length }) => length < 8)
  .sort((a, b) => a.length - b.length);

const token = (lane: number, step: number) => {
  const length = lanes[lane] ?? 8;
  const x = left + 8 + step * cell;
  const y = laneY(lane) + 8;
  const place = free.findIndex((slot) => slot.lane === lane);
  const gone = [
    [reset + step * 0.03, "transform:scale(1);opacity:1", ease.move],
    [reset + step * 0.03 + 0.3, "transform:scale(.4);opacity:0"],
  ] as const;
  if (step !== length)
    return block(
      x,
      y,
      step < length ? "ink" : "mid",
      part([
        [beat(step), "transform:scale(.4);opacity:0", ease.pop],
        [beat(step) + 0.22, "transform:scale(1);opacity:1"],
        ...gone,
      ]),
    );
  // The first token of the next request comes from the queue, which moves up each time.
  const queue = times(place, (turn) => {
    const at = beat(free[turn]?.length ?? 0) - 0.15;
    return [
      [at, to(wait - x, waitY(place - turn) - y), ease.move],
      [at + 0.22, to(wait - x, waitY(place - turn - 1) - y)],
    ] as const;
  }).flat();
  return block(
    x,
    y,
    "mid",
    part([
      ...(queue.length ? queue : [[0, to(wait - x, waitY(0) - y)] as const]),
      [beat(step) - 0.3, to(wait - x, waitY(0) - y), ease.land],
      [beat(step) + 0.2, `${to(0, 0)};opacity:1`],
      [reset + step * 0.03, `${to(0, 0)};opacity:1`],
      [reset + step * 0.03 + 0.2, `${to(0, 0)};opacity:0`],
    ]),
  );
};

/** Requests of different length share one batch. A free slot takes the next request at once. */
export const inference = picture(
  lanes
    .map(
      (_, lane) => tray(left, laneY(lane), 8, 1) + times(8, (step) => token(lane, step)).join(""),
    )
    .join("") +
    free
      .map((_, place) =>
        block(
          wait,
          waitY(place),
          "mid",
          part([
            [reset + 0.1 + place * 0.08, to(-90, 0), ease.land],
            [reset + 0.7 + place * 0.08, to(0, 0)],
          ]),
        ),
      )
      .join(""),
);
