import type { BoardSnapshot } from "@cogore/schema";

/** Phones held upright get a tall layout so the parts stay large enough to read. */
export const portraitQuery = "(max-width: 639px) and (orientation: portrait)";

const PART = { w: 144, h: 88 };
// Rows become columns and columns become rows. Columns are spread a little wider than
// rows, because a part is wider than it is tall.
const map = (x: number, y: number) => ({ x: y * 1.4, y: x * 0.85 });

/** The same board, turned on its side. Positions never change the test result. */
export function portraitBoard(board: BoardSnapshot): BoardSnapshot {
  return {
    ...board,
    parts: board.parts.map((part) => {
      const center = map(part.x + PART.w / 2, part.y + PART.h / 2);
      return {
        ...part,
        x: Math.round(center.x - PART.w / 2),
        y: Math.round(center.y - PART.h / 2),
      };
    }),
    zones: board.zones.map((zone) => {
      const corner = map(zone.x, zone.y);
      return {
        ...zone,
        x: Math.round(corner.x),
        y: Math.round(corner.y),
        w: Math.round(zone.h * 1.4),
        h: Math.round(zone.w * 0.85),
      };
    }),
  };
}
