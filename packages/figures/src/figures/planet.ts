import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import type { Vec2, Vec3 } from "../iso";
import { chip, disc, trace } from "../parts";
import { chamfer, circle, line3, onFloor } from "../solid";
import { el } from "../svg";
import { PLANET_LAYOUT as L, PLANET } from "./layouts";

const W = 600;

/** Coastlines as coarse lon/lat rings: a silkscreen print, not a survey. */
const LAND: [number, number][][] = [
  // North America, east
  [
    [-100, 66],
    [-64, 66],
    [-61, 60],
    [-56, 53],
    [-60, 48],
    [-66, 45],
    [-70, 43],
    [-74, 40.5],
    [-76, 37.5],
    [-80, 32],
    [-81, 27],
    [-80.5, 25],
    [-82.5, 27.5],
    [-84.5, 30],
    [-89, 30],
    [-94, 29.5],
    [-97, 27.5],
    [-97.5, 22],
    [-100, 22],
  ],
  // Greenland, south
  [
    [-55, 66],
    [-35, 66],
    [-40, 62],
    [-43.5, 60],
    [-49, 61.5],
    [-52, 64],
  ],
  // Iceland
  [
    [-24, 64],
    [-14, 64],
    [-13.5, 65.5],
    [-15, 66],
    [-22.5, 66],
  ],
  // Ireland
  [
    [-10, 51.8],
    [-6, 52.2],
    [-5.8, 54.5],
    [-7.5, 55.3],
    [-10, 54],
  ],
  // Great Britain
  [
    [-5.7, 50],
    [1.4, 51.1],
    [1.7, 52.7],
    [0, 53.5],
    [-1.6, 55.5],
    [-2, 57.5],
    [-4, 58.6],
    [-6, 57.5],
    [-5.5, 55.5],
    [-3.2, 54.2],
    [-4.5, 53.2],
    [-3.3, 51.5],
  ],
  // Europe, west
  [
    [-9.3, 43],
    [-9, 38.7],
    [-6, 36.2],
    [-2, 36.7],
    [0, 38.7],
    [3, 42],
    [4.5, 43.4],
    [8, 44],
    [12.5, 44],
    [15, 42],
    [18.5, 40.2],
    [20, 39.7],
    [20, 54.5],
    [14, 54],
    [11, 54],
    [8.5, 57],
    [8, 53.5],
    [4.5, 52.5],
    [2, 51],
    [-1.5, 49.7],
    [-4.5, 48.5],
    [-1.5, 46.5],
    [-1.5, 43.5],
  ],
  // Scandinavia, south
  [
    [5, 58.5],
    [10.5, 59],
    [12.5, 56],
    [16.5, 56.5],
    [18.5, 60],
    [17.5, 62.5],
    [20, 64],
    [20, 66],
    [13, 66],
    [8, 63],
    [5, 61],
  ],
  // Africa, north
  [
    [-17, 22],
    [-16, 28],
    [-10, 30],
    [-9.5, 33],
    [-6, 35.7],
    [0, 35.8],
    [10, 37.2],
    [11, 33.5],
    [20, 31],
    [20, 22],
  ],
];

const plan = (ring: [number, number][]): Vec2[] =>
  ring.map(([lon, lat]) => [PLANET.toX(lon), PLANET.toY(lat)]);

/**
 * Chapter 8 and the Light levels: a plate with a silkscreen map of the North Atlantic.
 * Fiber is copper with its detours; microwave hops from tower to tower; a low-orbit layer
 * on posts above the plate carries satellites joined by lasers. Light runs every path at the
 * speed of its medium.
 */
export function planetFigure(label: string): BuiltFigure {
  const top = PLANET.top;
  const orbit = PLANET.orbit;
  const extremes: Vec3[] = [
    ...corners(-6, -6, PLANET.w + 6, PLANET.d + 6, -10, top),
    ...L.strip.map(([x, y]): Vec3 => [x, y, orbit + 3]),
  ];
  // Seen from the south and a little from the east, so the map reads north up.
  const view = { pad: 8, azimuth: 70, elevation: 38 };
  const H = fitHeight(extremes, W, view);
  const scene = stage(extremes, W, H, view);
  const cam = scene.cam;
  const { chicago, newYork, london } = L.cities;

  // The plate on four feet, with the map, the cables and a ruler printed on it.
  for (const [x, y] of [
    [6, 6],
    [PLANET.w - 6, 6],
    [PLANET.w - 6, PLANET.d - 6],
    [6, PLANET.d - 6],
  ] as const)
    scene.solid(circle(x, y, 5, 14), -10, 4, { material: "chip" });
  const graticule: Vec2[][] = [];
  for (let lon = -90; lon <= 10; lon += 10)
    graticule.push([
      [PLANET.toX(lon), 0],
      [PLANET.toX(lon), PLANET.d],
    ]);
  for (let lat = 30; lat <= 60; lat += 10)
    graticule.push([
      [0, PLANET.toY(lat)],
      [PLANET.w, PLANET.toY(lat)],
    ]);
  const ruler: Vec2[][] = [];
  for (let lon = -100; lon <= 20; lon += 2) {
    const x = PLANET.toX(lon);
    ruler.push([
      [x, PLANET.d - 2],
      [x, PLANET.d - (lon % 10 === 0 ? 7 : 4.5)],
    ]);
  }
  scene.solid(chamfer(-6, -6, PLANET.w + 12, PLANET.d + 12, 6), -6, 6 + top, {
    material: "board",
    onTop:
      el("path", {
        class: "grid",
        d: graticule.map((points) => onFloor(cam, points, top)).join(""),
      }) +
      el("path", {
        class: "land",
        d: LAND.map((ring) => onFloor(cam, plan(ring), top, true)).join(""),
      }) +
      el("path", {
        class: "silk",
        d:
          ruler.map((points) => onFloor(cam, points, top)).join("") +
          onFloor(
            cam,
            [
              [0, PLANET.d - 2],
              [PLANET.w, PLANET.d - 2],
            ],
            top,
          ),
      }) +
      el("path", { class: "tr", "data-route": "land-fiber", d: trace(cam, L.landFiber, top) }) +
      el("path", { class: "tr", "data-route": "sea-fiber", d: trace(cam, L.seaFiber, top) }) +
      [chicago, newYork, london]
        .map(([x, y]) => el("path", { class: "pd", d: disc(cam, x, y, 3.6, top, 14) }))
        .join("") +
      "",
  });

  // Ground stations: a small package on each city pad.
  for (const [x, y] of [chicago, newYork, london])
    chip(scene, { x: x - 3, y: y - 2, w: 6, d: 4, z: top, h: 2, cut: 1, material: "metal" });

  // Microwave towers between Chicago and New York, a dish block on each.
  const towerTop = top + L.towerHeight;
  for (const [x, y] of L.towers) {
    scene.part({}, (part) => {
      part.solid(circle(x, y, 0.9, 8), top, L.towerHeight, { material: "metal", sides: "body" });
      part.solid(chamfer(x - 1.6, y - 1.6, 3.2, 3.2, 0.6), towerTop - 1, 2.6, {
        material: "metal",
      });
    });
  }
  const hops: Vec3[] = [
    [chicago[0], chicago[1], top + 2],
    ...L.towers.map(([x, y]): Vec3 => [x, y, towerTop + 0.6]),
    [newYork[0], newYork[1], top + 2],
  ];
  scene.push(
    {
      x0: chicago[0],
      x1: newYork[0],
      y0: Math.min(chicago[1], newYork[1]),
      y1: Math.max(chicago[1], newYork[1]),
      z0: towerTop + 1.7,
      z1: towerTop + 1.7,
    },
    el("path", { class: "mw", "data-route": "land-microwave", d: line3(cam, hops) }),
    1,
  );

  // The orbit layer: a strip on two posts (the up and down legs are vias), satellites on it.
  const strip = L.strip;
  const width = 7;
  for (const [x, y] of [newYork, london])
    scene.solid(circle(x, y, 1.3, 10), top + 2, orbit - top - 2, {
      material: "metal",
      sides: "body",
    });
  const segments: Vec2[][] = [];
  for (let i = 0; i < strip.length - 1; i++) {
    const [ax, ay] = strip[i] as Vec2;
    const [bx, by] = strip[i + 1] as Vec2;
    const half = width / 2;
    if (Math.abs(ay - by) < 0.01)
      segments.push(
        chamfer(
          Math.min(ax, bx) - (i === 0 ? half : 0),
          ay - half,
          Math.abs(bx - ax) + (i === 0 ? half : 0) + (i === strip.length - 2 ? half : 0),
          width,
        ),
      );
    else
      segments.push([
        [ax, ay - half],
        [ax, ay + half],
        [bx, by + half],
        [bx, by - half],
      ]);
  }
  for (const segment of segments) scene.solid(segment, orbit - 1.4, 1.4, { material: "board" });
  const laser: Vec3[] = strip.map(([x, y]) => [x, y, orbit + 0.1]);
  const satellites: Vec2[] = [
    [newYork[0] + 12, newYork[1]],
    [(strip[2] as Vec2)[0] + 16, london[1]],
    [(strip[2] as Vec2)[0] + 56, london[1]],
    [(strip[2] as Vec2)[0] + 96, london[1]],
  ];
  scene.push(
    { x0: newYork[0], x1: london[0], y0: london[1] - 4, y1: newYork[1] + 4, z0: orbit, z1: orbit },
    el("path", { class: "laser", "data-route": "sea-laser", "data-on": "", d: line3(cam, laser) }),
  );
  for (const [x, y] of satellites) {
    scene.part({}, (part) => {
      part.solid(chamfer(x - 8.5, y - 2, 5, 4, 0.4), orbit + 1.2, 0.5, {
        material: "die",
        sides: "body",
      });
      part.solid(chamfer(x + 3.5, y - 2, 5, 4, 0.4), orbit + 1.2, 0.5, {
        material: "die",
        sides: "body",
      });
      part.solid(chamfer(x - 3, y - 2.2, 6, 4.4, 1), orbit, 3, { material: "metal" });
    });
  }
  // Light marks run on and above the plate, so they paint last.
  scene.push(
    { x0: 0, x1: PLANET.w, y0: 0, y1: PLANET.d, z0: orbit + 6, z1: orbit + 6 },
    el("g", { "data-k": "marks" }),
    2,
  );

  return figureSvg("planet", scene, W, H, label);
}
