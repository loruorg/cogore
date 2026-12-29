/**
 * The memory ladder of one server: where a read finds its data. Times match the path parts
 * in `packages/content/catalog/path/parts` (hw.l1, hw.l2, hw.l3, hw.dram, hw.nvme); a unit
 * test checks them.
 */
export const CHIP_LEVELS = [
  { id: "l1", ns: 1 },
  { id: "l2", ns: 4 },
  { id: "l3", ns: 15 },
  { id: "dram", ns: 90 },
  { id: "nvme", ns: 75_000 },
] as const;

export type ChipLevel = (typeof CHIP_LEVELS)[number]["id"];

/** The level the static frame shows: the end of the walk. */
export const CHIP_START = CHIP_LEVELS.length - 1;

/** Time of one read that finds its data at level `index`, in ns, and how many L1 reads that is. */
export function chipRead(index: number) {
  const level = CHIP_LEVELS[Math.max(0, Math.min(CHIP_LEVELS.length - 1, index))] ?? CHIP_LEVELS[0];
  return { id: level.id, ns: level.ns, timesL1: level.ns / CHIP_LEVELS[0].ns };
}

/**
 * World layout of the chip figure, shared by the build and the live code. The board runs
 * along +x from the CPU package to the memory sticks and the drive. Die blocks are in die
 * coordinates (u along x, v along y) from the die origin.
 */
export const CHIP = {
  board: { w: 214, d: 120 },
  pkg: { x: 12, y: 20, w: 80, d: 80, h: 3 },
  die: { x: 22, y: 30, w: 60, d: 60, h: 1.4 },
  /** Core rows on the die, v from and to. The walk starts in row 1. */
  rows: [
    [2, 15],
    [16, 29],
    [30, 43],
    [44, 57],
  ] as const,
  walkRow: 2,
  core: { u0: 2, u1: 14 },
  l1: { u0: 14.6, u1: 17.4 },
  l2: { u0: 19, u1: 25 },
  l3: { u0: 27, u1: 47, v0: 2, v1: 58, cols: 3, rows: 7 },
  io: { u0: 49, u1: 58, v0: 2, v1: 28 },
  mc: { u0: 49, u1: 58, v0: 32, v1: 58 },
  /** Two memory modules lying flat, each in a connector along its -x long edge. */
  dimms: [100, 122] as const,
  dimm: { y0: 62, y1: 112, w: 18 },
  nvme: { x0: 132, x1: 204, y0: 34, y1: 56 },
} as const;

type P3 = readonly [number, number, number];

/**
 * The tracks a read follows from the core, in world points: over the die to the level that
 * holds the data. `stops[i]` is the fraction of the track where level i sits.
 */
export function chipTracks(top = 10) {
  const { die, rows, walkRow } = CHIP;
  const row = rows[walkRow] ?? rows[0];
  const v = die.y + (row[0] + row[1]) / 2;
  const z = top + CHIP.pkg.h + CHIP.die.h + 0.3;
  const pz = top + CHIP.pkg.h + 0.3;
  const bz = top + 0.3;
  const at = (u: number) => die.x + u;
  const core: P3 = [at(8), v, z];
  const l1: P3 = [at((CHIP.l1.u0 + CHIP.l1.u1) / 2), v, z];
  const l2: P3 = [at((CHIP.l2.u0 + CHIP.l2.u1) / 2), v, z];
  const l3: P3 = [at((CHIP.l3.u0 + CHIP.l3.u1) / 2), v, z];
  const mcV = die.y + (CHIP.mc.v0 + CHIP.mc.v1) / 2;
  const ioV = die.y + (CHIP.io.v0 + CHIP.io.v1) / 2;
  const dieEdge = die.x + die.w;
  const pkgEdge = CHIP.pkg.x + CHIP.pkg.w;
  // From the middle of the L3, a 45 degree leg to the controller row, then out of the die.
  const leg = (to: number): P3[] => [
    [l3[0] + Math.abs(to - v), to, z],
    [dieEdge, to, z],
    [dieEdge, to, pz],
    [pkgEdge, to, pz],
    [pkgEdge, to, bz],
  ];
  const dram: P3[] = [l3, ...leg(mcV), [CHIP.dimms[0] + 1.5, mcV, bz]];
  const nvme: P3[] = [l3, ...leg(ioV), [CHIP.nvme.x0 + 16, ioV, bz]];
  return { head: [core, l1, l2, l3] as P3[], dram, nvme };
}
