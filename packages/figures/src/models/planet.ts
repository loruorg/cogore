/**
 * Light on a planet. Constants match `packages/content/catalog/physics.json` (a unit test
 * checks them): the speed of light, the sphere radius and the group index of each medium.
 */
export const LIGHT = {
  c: 299_792_458,
  radiusM: 6_371_000,
  index: { smf: 1.4682, air: 1.0003, vacuum: 1 },
  /** Default route factor of a land fiber path (catalog default for a region). */
  landRoute: 1.3,
  /** Subsea cables run close to the great circle between landing stations. */
  seaRoute: 1.1,
  /** Microwave towers stand near the great circle. */
  towerRoute: 1.01,
  /** Low orbit shell height. */
  orbitM: 550_000,
} as const;

export interface City {
  lat: number;
  lon: number;
}

export const CITIES = {
  chicago: { lat: 41.88, lon: -87.63 },
  newYork: { lat: 40.71, lon: -74.01 },
  london: { lat: 51.51, lon: -0.13 },
} as const satisfies Record<string, City>;

const RAD = Math.PI / 180;

/** Central angle between two cities, radians (haversine). */
export function angle(a: City, b: City): number {
  const dLat = (b.lat - a.lat) * RAD;
  const dLon = (b.lon - a.lon) * RAD;
  const h =
    Math.sin(dLat / 2) ** 2 +
    Math.cos(a.lat * RAD) * Math.cos(b.lat * RAD) * Math.sin(dLon / 2) ** 2;
  return 2 * Math.asin(Math.min(1, Math.sqrt(h)));
}

/** Great-circle distance on the surface, km. */
export function surfaceKm(a: City, b: City): number {
  return (angle(a, b) * LIGHT.radiusM) / 1000;
}

export type PathKind = "fiber" | "sea" | "microwave" | "laser";

export interface PathResult {
  /** Length the light travels, km. */
  km: number;
  /** One-way delay, ms. */
  ms: number;
}

/** Length and one-way delay of a path between two cities. */
export function lightPath(kind: PathKind, a: City, b: City): PathResult {
  const surface = surfaceKm(a, b);
  let km: number;
  let index: number;
  if (kind === "laser") {
    // Up to the shell, along the shell, and down again.
    const shell = ((LIGHT.radiusM + LIGHT.orbitM) * angle(a, b)) / 1000;
    km = shell + (2 * LIGHT.orbitM) / 1000;
    index = LIGHT.index.vacuum;
  } else if (kind === "microwave") {
    km = surface * LIGHT.towerRoute;
    index = LIGHT.index.air;
  } else {
    km = surface * (kind === "sea" ? LIGHT.seaRoute : LIGHT.landRoute);
    index = LIGHT.index.smf;
  }
  return { km, ms: (km * 1000 * index * 1000) / LIGHT.c };
}

/** The four paths the planet figure races. */
export const ROUTES = [
  { id: "land-fiber", kind: "fiber", from: "chicago", to: "newYork" },
  { id: "land-microwave", kind: "microwave", from: "chicago", to: "newYork" },
  { id: "sea-fiber", kind: "sea", from: "newYork", to: "london" },
  { id: "sea-laser", kind: "laser", from: "newYork", to: "london" },
] as const satisfies readonly {
  id: string;
  kind: PathKind;
  from: keyof typeof CITIES;
  to: keyof typeof CITIES;
}[];

export type RouteId = (typeof ROUTES)[number]["id"];

/** The route the static frame names: the one that surprises most. */
export const DEFAULT_ROUTE: RouteId = "sea-laser";

export function route(id: RouteId): PathResult {
  const spec = ROUTES.find((item) => item.id === id) ?? ROUTES[0];
  return lightPath(spec.kind, CITIES[spec.from], CITIES[spec.to]);
}
