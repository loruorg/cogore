import type { Vec2, Vec3 } from "../iso";

/**
 * World layouts that the build and the live code share. Plain data only, so the live
 * chunks carry no drawing code.
 */

/** Top face height of a chapter board. */
export const TOP = 10;

export const MACHINE_LAYOUT: { req: Vec2[]; resp: Vec2[]; cores: number } = {
  req: [
    [33.2, 65.5],
    [70, 65.5],
  ],
  resp: [
    [70, 72.5],
    [33.2, 72.5],
  ],
  cores: 8,
};

export const CACHING_LAYOUT = {
  req: [
    [33.2, 60],
    [168.8, 60],
  ] as Vec2[],
  resp: [
    [168.8, 67],
    [33.2, 67],
  ] as Vec2[],
  /** Where hits turn back: the input legs of the cache. */
  hitX: 108.8,
  cache: { x: 112, y: 26, w: 40, d: 78, cols: 4, rows: 8 },
  db: { x: 172, y: 36, w: 50, d: 56 },
};

/** An octilinear route that leaves along +x, bends 45 degrees at `bend`, and ends along +x. */
export function octiRoute(a: Vec2, b: Vec2, bend: number): Vec2[] {
  const dy = b[1] - a[1];
  if (Math.abs(dy) < 0.01) return [a, b];
  const knee = Math.min(bend, b[0] - Math.abs(dy));
  return [a, [knee, a[1]], [knee + Math.abs(dy), b[1]], b];
}

const rows = (count: number, first: number, pitch: number) =>
  Array.from({ length: count }, (_, i) => first + i * pitch);

const fleetLegs = [66, 72.5, 79, 91, 97.5, 104];
const fleetRows = rows(6, 18, 26);
export const FLEET_LAYOUT = {
  in: [
    [33.2, 81.5],
    [42.8, 81.5],
  ] as Vec2[],
  out: [
    [42.8, 88.5],
    [33.2, 88.5],
  ] as Vec2[],
  lb: { x: 46, y: 60, w: 40, d: 50, legs: fleetLegs },
  server: { x: 150, w: 36, d: 20 },
  rows: fleetRows,
  routes: fleetLegs.map((y, i) => octiRoute([89.2, y], [146.4, fleetRows[i] as number], 100)),
};

const queueLegs = [62, 67, 72, 77, 82];
const queueRows = rows(5, 17, 28);
export const QUEUE_LAYOUT = {
  feed: [
    [49.2, 72],
    [70.8, 72],
  ] as Vec2[],
  producer: { x: 10, y: 50, w: 36, d: 44 },
  fifo: { x: 74, y: 56, w: 96, d: 32, cells: 12 },
  worker: { x: 228, w: 30, d: 22 },
  rows: queueRows,
  routes: queueLegs.map((y, i) => octiRoute([173.2, y], [224.4, queueRows[i] as number], 178)),
  legs: queueLegs,
};

const failureLegs = [74, 85, 96];
const failureRows = [31, 81, 131];
export const FAILURE_LAYOUT = {
  in: FLEET_LAYOUT.in,
  out: FLEET_LAYOUT.out,
  lb: { x: 46, y: 62, w: 40, d: 46, legs: failureLegs },
  replica: { x: 150, w: 40, d: 34 },
  rows: failureRows,
  routes: failureLegs.map((y, i) => octiRoute([89.2, y], [146.4, failureRows[i] as number], 100)),
};

/**
 * A delay line: from `start` along +x to `x0`, then `runs` vertical runs 12 units apart that
 * turn with 45 degree corners between `top` and `bottom`, then along +x to `end`. An odd
 * number of runs ends at the bottom.
 */
function meander(
  start: Vec2,
  end: Vec2,
  x0: number,
  runs: number,
  top: number,
  bottom: number,
): Vec2[] {
  const points: Vec2[] = [start, [x0, start[1]]];
  for (let i = 0; i < runs; i++) {
    const x = x0 + 12 * i;
    const down = i % 2 === 0;
    const y = down ? bottom : top;
    points.push([x, y]);
    if (i < runs - 1) {
      const turn = down ? 4 : -4;
      points.push([x + 4, y + turn], [x + 8, y + turn], [x + 12, y]);
    }
  }
  const last = points[points.length - 1] as Vec2;
  const rise = Math.abs(end[1] - last[1]);
  points.push([last[0] + rise, end[1]], end);
  return points;
}

export const COPIES_LAYOUT = {
  in: [
    [33.2, 96.5],
    [42.8, 96.5],
  ] as Vec2[],
  out: [
    [42.8, 103.5],
    [33.2, 103.5],
  ] as Vec2[],
  primary: { x: 46, y: 74, w: 50, d: 52 },
  near: { x: 136, y: 38, w: 36, d: 30 },
  far: { x: 210, y: 128, w: 36, d: 30 },
  nearRoute: octiRoute([99.2, 82], [132.4, 53], 106),
  farRoute: meander([99.2, 118], [206.4, 143], 116, 7, 108, 150),
};

const shardLegs = [70, 79, 91, 100];
const shardRows = rows(4, 22, 40);
export const SHARDS_LAYOUT = {
  in: FLEET_LAYOUT.in,
  out: FLEET_LAYOUT.out,
  router: { x: 46, y: 58, w: 40, d: 54, legs: shardLegs },
  shard: { x: 150, w: 38, d: 28 },
  rows: shardRows,
  routes: shardLegs.map((y, i) => octiRoute([89.2, y], [146.4, shardRows[i] as number], 100)),
};

/** Planet plate: equirectangular, 2.5 units per degree, from 100 W to 20 E and 66 N to 22 N. */
export const PLANET = {
  w: 300,
  d: 110,
  top: 4,
  orbit: 46,
  toX: (lon: number) => (lon + 100) * 2.5,
  toY: (lat: number) => (66 - lat) * 2.5,
};

const city = (lon: number, lat: number): Vec2 => [PLANET.toX(lon), PLANET.toY(lat)];
const chicago = city(-87.63, 41.88);
const newYork = city(-74.01, 40.71);
const london = city(-0.13, 51.51);
const towerCount = 5;
const towers: Vec2[] = Array.from({ length: towerCount }, (_, i) => {
  const t = (i + 1) / (towerCount + 1);
  return [chicago[0] + (newYork[0] - chicago[0]) * t, chicago[1] + (newYork[1] - chicago[1]) * t];
});

export const PLANET_LAYOUT = {
  cities: { chicago, newYork, london },
  towers,
  towerHeight: 14,
  /** Land fiber with its detour (the route factor), at 0 and 45 degrees. */
  landFiber: [
    chicago,
    [chicago[0] + 5, chicago[1]],
    [chicago[0] + 15, chicago[1] + 10],
    [chicago[0] + 22, chicago[1] + 10],
    [chicago[0] + 22 + (chicago[1] + 10 - newYork[1]), newYork[1]],
    newYork,
  ] as Vec2[],
  /** The subsea cable: out of New York, up the coast, across, into London. */
  seaFiber: [
    newYork,
    [newYork[0] + 8, newYork[1]],
    [newYork[0] + 8 + 23, newYork[1] - 23],
    [london[0] - (newYork[1] - 23 - london[1]), newYork[1] - 23],
    [london[0], london[1]],
  ] as Vec2[],
  /** The orbit layer: a strip above the cities, octilinear like the board. */
  strip: [
    [newYork[0], newYork[1]],
    [newYork[0] + 26, newYork[1]],
    [newYork[0] + 26 + 27, london[1]],
    [london[0], london[1]],
  ] as Vec2[],
};

/** The rack, in centimeters: 8 servers, a top-of-rack switch, two PDUs on the right. */
export const RACK_LAYOUT = {
  servers: 8,
  serverZ: (i: number) => 8 + i * 8.5,
  serverH: 7,
  switchZ: 78,
  /** Height of the top plate. */
  roof: 92,
  pduA: { x: 60, y: 4, w: 4, d: 6 },
  pduB: { x: 60, y: 88, w: 4, d: 6 },
  /** Feed cables from each PDU down to its floor pad. */
  feedA: [
    [62, 7, 6],
    [62, 7, 0.3],
    [80, 7, 0.3],
  ] as Vec3[],
  feedB: [
    [62, 91, 6],
    [62, 91, 0.3],
    [80, 91, 0.3],
  ] as Vec3[],
  /** Server i cord to feed A (back) and feed B (front), along the right side. */
  cordA: (i: number): Vec3[] => {
    const z = 8 + i * 8.5 + 2.5;
    return [
      [57, 40, z],
      [61, 40, z],
      [61, 10, z],
    ];
  },
  cordB: (i: number): Vec3[] => {
    const z = 8 + i * 8.5 + 4.5;
    return [
      [57, 56, z],
      [61, 56, z],
      [61, 88, z],
    ];
  },
  /** Network cable from switch port i down the front left to server i. */
  net: (i: number): Vec3[] => {
    const x = 5 + i * 0.8;
    return [
      [x + 4, 98.6, 82],
      [x, 99.2, 80],
      [x, 99.2, 8 + i * 8.5 + 3.5],
    ];
  },
};

/** The ladder ruler: one decade per segment along x. */
export const LADDER = {
  top: 4,
  depth: 40,
  line: 18,
  row: 8,
  margin: 14,
  perDecade: 40,
  x: (log: number, first: number) => 14 + (log - first) * 40,
};
