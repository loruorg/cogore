/**
 * Bandwidth: a host sends images of 2 MB over its network card. 100 images/s need
 * 100 x 2 MB x 8 = 1,600 Mbps, so they do not fit on 1,000 Mbps; the extra bytes wait in the
 * card's queue or fail. A 10,000 Mbps card carries them.
 */
export const LINK = {
  imageMb: 2,
  rates: [25, 50, 75, 100, 125, 150] as const,
  start: 3,
  nics: [1000, 10_000] as const,
  /** Mbps that one lane of the duct carries (one lane per 1,000 Mbps). */
  lane: 1000,
  /** Mbps that one mark stands for. */
  mark: 400,
} as const;

export function link(rateIndex: number, nicIndex: number) {
  const rate = LINK.rates[Math.max(0, Math.min(LINK.rates.length - 1, rateIndex))] ?? 100;
  const capacity = LINK.nics[nicIndex ? 1 : 0];
  const demand = rate * LINK.imageMb * 8;
  return { rate, capacity, demand, fits: demand <= capacity, lanes: capacity / LINK.lane };
}

/** World layout: CPU and network card on a host board, a ten-lane duct to a switch. */
export const LINK_LAYOUT = {
  board: { w: 210, d: 100 },
  cpu: { x: 14, y: 34, w: 30, d: 30 },
  nic: { x: 58, y: 36, w: 22, d: 26 },
  duct: { x0: 82, x1: 166, y0: 39, y1: 59, z: 3, h: 4 },
  sw: { x: 168, y: 28, w: 32, d: 42 },
  lanes: 10,
} as const;

/** Plan y of lane k. */
export function laneY(k: number): number {
  const { duct, lanes } = LINK_LAYOUT;
  return duct.y0 + 1 + ((k + 0.5) * (duct.y1 - duct.y0 - 2)) / lanes;
}
