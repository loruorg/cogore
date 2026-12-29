/**
 * The page that is not on the board: requests run along traces that end at the broken edge
 * of a board snapped out of its panel (a row of mouse bites), and stop there.
 */
export const NOTFOUND_LAYOUT = {
  board: { w: 210, d: 96 },
  entry: { x: 6, y: 32, w: 24, d: 30 },
  router: { x: 52, y: 30, w: 30, d: 34 },
  /** Lanes from the router to the broken edge. */
  lanes: [38, 47, 56] as const,
  /** Where the copper ends: just before the line of bites. */
  end: 196,
  bites: { x: 202, from: 8, to: 88, step: 6 },
  /** The silkscreen "404": digit cells, origin and size. */
  print: { x: 104, y: 66, w: 14, d: 22, gap: 8 },
} as const;

/** The plan route of lane i: out of the router's right side, straight to the edge. */
export function notfoundRoute(i: number): [number, number][] {
  const { router, lanes, end } = NOTFOUND_LAYOUT;
  const y = lanes[i] ?? lanes[0];
  return [
    [router.x + router.w + 3.2, y],
    [end, y],
  ];
}

/** Silkscreen strokes of one digit (4 or 0) in a w x d cell: octilinear lines. */
export function digit(
  char: "4" | "0",
  x: number,
  y: number,
  w: number,
  d: number,
): [number, number][][] {
  if (char === "0")
    return [
      [
        [x + 3, y],
        [x + w - 3, y],
        [x + w, y + 3],
        [x + w, y + d - 3],
        [x + w - 3, y + d],
        [x + 3, y + d],
        [x, y + d - 3],
        [x, y + 3],
        [x + 3, y],
      ],
    ];
  return [
    [
      [x, y],
      [x, y + d * 0.6],
      [x + w, y + d * 0.6],
    ],
    [
      [x + w * 0.7, y],
      [x + w * 0.7, y + d],
    ],
  ];
}
