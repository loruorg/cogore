/**
 * A datacenter floor: two rows of four racks. The front row (row 1) hangs on power feed A,
 * the back row (row 0) on feed B; each rack has its own top-of-rack switch. Three database
 * replicas, and the load needs two. A failure domain is everything one fault stops: a rack
 * (its switch) or a row (its feed).
 */
export const DC = {
  rows: 2,
  racks: 4,
  replicas: 3,
  need: 2,
  /** The rack whose switch fails first: front row, second rack. */
  badRack: { row: 1, rack: 1 },
  /** The row whose feed fails next: feed A, the front row. */
  badRow: 1,
} as const;

export interface Slot {
  row: number;
  rack: number;
}

/** Where the three replicas live: all in one rack, all in one row, or over both rows. */
export const PLACEMENTS: readonly (readonly Slot[])[] = [
  [
    { row: 1, rack: 1 },
    { row: 1, rack: 1 },
    { row: 1, rack: 1 },
  ],
  [
    { row: 1, rack: 0 },
    { row: 1, rack: 1 },
    { row: 1, rack: 2 },
  ],
  [
    { row: 1, rack: 0 },
    { row: 0, rack: 1 },
    { row: 0, rack: 2 },
  ],
];
export const PLACEMENT_IDS = ["one-rack", "one-row", "two-rows"] as const;
export const DC_START = 2;

/** Fault steps in the order a tap applies them: none, the rack switch, then feed A too. */
export const FAULTS = ["none", "switch", "feed"] as const;
export type Fault = (typeof FAULTS)[number];

/** Is a rack up after the faults so far? */
export function rackUp(row: number, rack: number, step: number): boolean {
  if (step >= 1 && row === DC.badRack.row && rack === DC.badRack.rack) return false;
  if (step >= 2 && row === DC.badRow) return false;
  return true;
}

/** Replicas that still serve after `step` faults, and whether they carry the load. */
export function survivors(placement: number, step: number) {
  const slots = PLACEMENTS[placement] ?? PLACEMENTS[DC_START] ?? [];
  const up = slots.filter((slot) => rackUp(slot.row, slot.rack, step)).length;
  return { up, total: slots.length, served: up >= DC.need };
}

/**
 * World layout, shared by the build and the live code (units about 3 cm). Power and network
 * run overhead, so the front row never hides them: a busway along each row, a tray over the
 * aisle with a cross run per column to each top-of-rack switch.
 */
export const DC_LAYOUT = {
  floor: { x: -8, y: -6, w: 144, d: 100 },
  rack: { w: 18, d: 22, h: 40, pitch: 22, x0: 16 },
  /** The plan y of each row (back edge). */
  rowY: [12, 56] as const,
  spine: { x: -2, y: 40, w: 12, d: 12, h: 50 },
  /** Network tray: height, plan y over the aisle, and the x offset of each cross run. */
  tray: { z: 54, y: 46, dx: 13 },
  /** Busway height, one per row along the row center. */
  busZ: 45,
  feeds: [
    { x: 108, w: 14, d: 14 },
    { x: 108, w: 14, d: 14 },
  ] as const,
  /** Front units of a rack: count, height of one, first one from the floor. */
  units: 6,
  unitH: 5,
  unitZ: 5,
} as const;

export function rackX(rack: number): number {
  return DC_LAYOUT.rack.x0 + rack * DC_LAYOUT.rack.pitch;
}

/**
 * Plan y on the roofs of a row: the busway near the back, the switch in the middle, the
 * replica pads at the front edge, where nothing overhead hides them.
 */
export function rowLines(row: number) {
  const y0 = DC_LAYOUT.rowY[row] ?? 0;
  return { bus: y0 + 5, tor: y0 + 11.6, pads: y0 + 16.4, y0 };
}
