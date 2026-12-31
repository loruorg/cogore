/**
 * The picture of the machine: two banks of 8 by 8 nodes with one switch between them. The still
 * (Cluster.astro) and the live canvas (cluster.ts) use the same places and the same light.
 */
export const wide = 720;
export const high = 296;
export const nodeCount = 128;
export const node = { width: 35, height: 31, face: 27, radius: 8 };
export const spine = { x: 350, width: 20 };
/** The edge of the left bank and of the right bank, where the links to the switch start. */
export const banks = [322, 398] as const;

const pitch = { x: 41, y: 37 };
const top = 3;

export const rowTop = (row: number) => top + pitch.y * row;

/** The place of a node from its index, and how many steps it is from the switch. */
export function place(index: number) {
  const column = index % 16;
  const row = Math.floor(index / 16);
  return {
    x: column * pitch.x + (column > 7 ? 70 : 0),
    y: rowTop(row),
    far: Math.hypot(column > 7 ? column - 7 : 8 - column, (row - 3.5) * 0.7),
  };
}

/** The time of one training step on the screen, in seconds. */
export const beat = 2.4;
/** The point of a step that a still shows: the exchange is half way through the banks. */
export const held = 0.95;
/** The light of a node that waits, 0 to 1. */
export const rest = 0.28;

/** The light of a node, `at` seconds into a step: the exchange runs out from the switch. */
export function glow(far: number, at: number) {
  const behind = at * 5.8 - far;
  return behind < 0 ? Math.max(0, 1 + behind / 1.4) : Math.exp(-behind / 3.8);
}

/** The nodes that fail in the picture of the home page, one after the other. */
export const failures = [43, 86, 34, 91, 60, 101] as const;
