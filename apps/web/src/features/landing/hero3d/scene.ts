/**
 * The hero board as data. The static poster (build time) and the live three.js scene
 * (browser) both read this file, so the two pictures line up in the same box.
 * World units: x to the right, y up, z toward the viewer. The board top is at y = 0.
 */
import { STORY } from "@cogore/figures/models/story";

export type Vec3 = readonly [number, number, number];

/** Width / height of the hero box. The poster viewBox and the canvas use it. */
export const ASPECT = 16 / 10;
export const POSTER_W = 1200;
export const POSTER_H = POSTER_W / ASPECT;

export interface Block {
  id: "users" | "api" | "cache" | "db";
  /** Center on the board, x and z. */
  x: number;
  z: number;
  /** Size along x and z. */
  w: number;
  d: number;
  /** Height above the board top. */
  h: number;
  /** Corner radius. */
  r: number;
}

export const SLAB = { w: 10.6, d: 6.2, h: 0.36, r: 0.5 } as const;

export const USERS: Block = { id: "users", x: -4.2, z: 0, w: 1.3, d: 1.7, h: 0.62, r: 0.24 };
export const API: Block = { id: "api", x: -1.55, z: 0, w: 1.8, d: 1.8, h: 0.3, r: 0.2 };
export const CACHE: Block = { id: "cache", x: 0.95, z: 0, w: 1.3, d: 1.3, h: 0.28, r: 0.18 };
export const DB: Block = { id: "db", x: 3.45, z: 0, w: 2.3, d: 2.3, h: 0.44, r: 0.26 };
export const BLOCKS = [USERS, API, CACHE, DB] as const;

/** The pin count along one side of a package. Live and poster use the same rows. */
export function pinCount(b: Block) {
  return Math.max(3, Math.round((b.w - 2 * b.r) / 0.26));
}

/** Silkscreen names on the chip tops. Product names are not translated. */
export function chipNames(users: string): Record<Block["id"], string> {
  return { users, api: "API", cache: "Redis", db: "Postgres" };
}

/** Label size in board units, so long names still fit the top of their part. */
export function labelSize(b: Block, text: string) {
  const base = b.id === "db" ? 0.36 : b.id === "users" ? 0.27 : b.id === "cache" ? 0.27 : 0.32;
  // Geist at weight 600 averages about 0.58 em per character.
  const fit = (b.w - 0.36) / Math.max(1, text.length * 0.58);
  return Math.min(base, fit);
}

/** Traffic lanes (z offsets) shared by the user link and the API to Postgres link. */
export const LANES = [-0.42, 0, 0.42] as const;
/** The user link: from Users to the API. */
export const LINK_A = { from: USERS.x + USERS.w / 2, to: API.x - API.w / 2 } as const;
/** The hot link: from the API to Postgres. The cache lands on it. */
export const LINK_B = { from: API.x + API.w / 2, to: DB.x - DB.w / 2 } as const;
/** Reads turn back here when the cache is on the link. */
export const CACHE_FACE = CACHE.x - CACHE.w / 2 + 0.12;
export const TRACE_W = 0.085;

/** Silkscreen outlines and short decorative traces (x, z points). They carry no traffic. */
export const DECOR: readonly (readonly [number, number])[][] = [
  [
    [2.9, -1.35],
    [2.9, -2.05],
    [3.45, -2.6],
    [4.85, -2.6],
  ],
  [
    [4.0, -1.35],
    [4.0, -1.7],
    [4.3, -2.0],
    [4.85, -2.0],
  ],
  [
    [-1.95, 1.1],
    [-1.95, 1.85],
    [-1.4, 2.4],
    [0.4, 2.4],
  ],
  [
    [-1.15, 1.1],
    [-1.15, 1.5],
    [-0.8, 1.85],
    [1.25, 1.85],
    [1.75, 2.35],
    [2.6, 2.35],
  ],
  [
    [-1.55, -1.1],
    [-1.55, -1.9],
    [-2.1, -2.45],
    [-4.7, -2.45],
  ],
];
/** Vias at the ends of decorative traces. */
export const VIAS: readonly (readonly [number, number])[] = [
  [4.85, -2.6],
  [4.85, -2.0],
  [0.4, 2.4],
  [2.6, 2.35],
  [-4.7, -2.45],
  [3.9, 2.25],
  [4.3, 2.25],
];

/** The camera: target, distance, elevation and azimuth (degrees), vertical field of view. */
export const CAMERA = {
  target: [0.05, -0.35, 0.35] as Vec3,
  distance: 15.6,
  elevation: 40,
  azimuth: -16,
  fov: 30,
};

export function cameraPosition(azimuth = CAMERA.azimuth, elevation = CAMERA.elevation): Vec3 {
  const az = (azimuth * Math.PI) / 180;
  const el = (elevation * Math.PI) / 180;
  const [tx, ty, tz] = CAMERA.target;
  const d = CAMERA.distance;
  return [
    tx + d * Math.sin(az) * Math.cos(el),
    ty + d * Math.sin(el),
    tz + d * Math.cos(az) * Math.cos(el),
  ];
}

/**
 * A perspective projection with the same math as a three.js PerspectiveCamera that looks at
 * the target with y up. Returns poster pixels.
 */
export function projector(width = POSTER_W, height = POSTER_H) {
  const eye = cameraPosition();
  const [tx, ty, tz] = CAMERA.target;
  // Camera axes: forward f, right r, up u.
  let fx = tx - eye[0],
    fy = ty - eye[1],
    fz = tz - eye[2];
  const fl = Math.hypot(fx, fy, fz);
  fx /= fl;
  fy /= fl;
  fz /= fl;
  // r = f x (0,1,0)
  let rx = -fz,
    rz = fx;
  const rl = Math.hypot(rx, rz);
  rx /= rl;
  rz /= rl;
  // u = r x f
  const ux = -rz * fy,
    uy = rz * fx - rx * fz,
    uz = rx * fy;
  const t = Math.tan(((CAMERA.fov / 2) * Math.PI) / 180);
  const aspect = width / height;
  return (p: Vec3): [number, number] => {
    const dx = p[0] - eye[0],
      dy = p[1] - eye[1],
      dz = p[2] - eye[2];
    const vx = dx * rx + dz * rz;
    const vy = dx * ux + dy * uy + dz * uz;
    const vz = dx * fx + dy * fy + dz * fz;
    const nx = vx / vz / (t * aspect);
    const ny = vy / vz / t;
    return [((nx + 1) / 2) * width, ((1 - ny) / 2) * height];
  };
}

/** A rounded rectangle outline in the xz plane, with angles that grow from +x toward +z. */
export function roundedOutline(
  cx: number,
  cz: number,
  w: number,
  d: number,
  r: number,
  steps = 4,
): [number, number][] {
  const points: [number, number][] = [];
  const corners: [number, number, number][] = [
    [cx + w / 2 - r, cz + d / 2 - r, 0],
    [cx - w / 2 + r, cz + d / 2 - r, Math.PI / 2],
    [cx - w / 2 + r, cz - d / 2 + r, Math.PI],
    [cx + w / 2 - r, cz - d / 2 + r, 1.5 * Math.PI],
  ];
  for (const [x, z, start] of corners)
    for (let i = 0; i <= steps; i++) {
      const a = start + (i / steps) * (Math.PI / 2);
      points.push([x + r * Math.cos(a), z + r * Math.sin(a)]);
    }
  return points;
}

/** Board points of the three readouts over the board, so both pictures place them alike. */
export const TAGS = {
  /** The send rate, over Users. */
  users: [USERS.x, USERS.h + 0.25, USERS.z - USERS.d / 2 - 0.1] as Vec3,
  /** Reads against capacity, on the board in front of Postgres. */
  db: [DB.x - 0.1, 0, DB.z + DB.d / 2 + 0.42] as Vec3,
  /** The p99 goal, over the back of Postgres. */
  goal: [DB.x + 0.15, DB.h + 0.95, DB.z - DB.d / 2] as Vec3,
} as const;

/** A tag point as percent of the hero box. */
export function tagAnchor(point: Vec3, project = projector()): [number, number] {
  const [x, y] = project(point);
  return [(x / POSTER_W) * 100, (y / POSTER_H) * 100];
}

/** The numbers of the story. They come from the landing model, so every page agrees. */
export const NUMBERS = {
  /** Requests per second from Users. */
  rate: STORY.rate,
  /** Reads per second Postgres can serve. */
  capacity: STORY.capacity,
  /** Reads that reach Postgres with the cache on the link. */
  cached: Math.round((STORY.rate * (1 - STORY.hit)) / 10) * 10,
  /** Share of reads the cache answers. */
  hit: STORY.hit,
} as const;

/** One loop of the story, in seconds. */
export const LOOP = 12;
/** Story marks, in seconds from the start of a loop. */
export const MARK = {
  /** The cache starts to lift off the link. */
  lift: 1.6,
  /** The cache is gone. */
  gone: 2.3,
  /** The p99 goal fails. */
  fail: 3.2,
  /** The cache shows high over the link and starts to fall. */
  drop: 5.7,
  /** The cache lands on the link. */
  land: 6.15,
  /** The p99 goal passes again. */
  pass: 7.5,
} as const;
const TOP = 3.2;

export interface Phase {
  /** Height of the cache over its spot. 0 is landed. */
  lift: number;
  /** Cache scale across (x and z) and up (y): squash and stretch at the landing. */
  spread: number;
  stretch: number;
  /** 0 to 1: opacity of the cache. */
  cacheAlpha: number;
  /** The cache is on the link and answers reads. */
  cacheOn: boolean;
  /** Postgres heat, 0 cool to 1 melting. */
  heat: number;
  /** Reads per second that reach Postgres. */
  reads: number;
  /** 0 to 1: the energize flash after the landing. */
  energize: number;
  /** The goal chip shows the pass state. */
  goalOk: boolean;
}

const clamp01 = (v: number) => Math.min(1, Math.max(0, v));
const smooth = (v: number) => {
  const k = clamp01(v);
  return k * k * (3 - 2 * k);
};
const COOL = 0.04;

/** Postgres heat at a story time: it builds while the cache is away and drains after. */
function heatAt(t: number): number {
  if (t < MARK.lift + 0.3) return COOL;
  const peak = (u: number) => COOL + (1 - COOL) * smooth((u - MARK.lift - 0.3) / 1.6);
  if (t < MARK.land) return peak(t);
  return COOL + (peak(MARK.land) - COOL) * Math.exp(-(t - MARK.land) * 2.2);
}

/** Reads on Postgres: they count up when the cache leaves and down when it lands. */
function readsAt(t: number): number {
  const { rate, cached } = NUMBERS;
  if (t < MARK.lift) return cached;
  if (t < MARK.land) return cached + (rate - cached) * smooth((t - MARK.lift - 0.2) / 0.9);
  return rate - (rate - cached) * smooth((t - MARK.land) / 0.7);
}

/**
 * The story on a timeline. 0 s matches the poster: the cache sits on the link and Postgres
 * is cool. The cache lifts off, Postgres heats and fails the goal, the cache drops back with
 * a spring, the flow splits, the heat drains and the goal passes.
 */
export function phase(time: number): Phase {
  const t = ((time % LOOP) + LOOP) % LOOP;
  let lift = 0,
    alpha = 1,
    spread = 1,
    stretch = 1,
    energize = 0;
  if (t >= MARK.lift && t < MARK.gone) {
    const k = (t - MARK.lift) / (MARK.gone - MARK.lift);
    lift = TOP * k * k * k;
    // Opaque while it is near the board, so nothing shows through it.
    alpha = 1 - smooth((k - 0.6) / 0.4);
    stretch = 1 + 0.08 * Math.sin(Math.PI * k);
  } else if (t >= MARK.gone && t < MARK.drop) {
    alpha = 0;
    lift = TOP;
  } else if (t >= MARK.drop && t < MARK.land) {
    const k = (t - MARK.drop) / (MARK.land - MARK.drop);
    lift = TOP * (1 - k * k);
    alpha = smooth(k / 0.3);
    stretch = 1 + 0.1 * k;
    spread = 1 - 0.04 * k;
  } else if (t >= MARK.land) {
    const u = t - MARK.land;
    // A damped spring: one small hop, a squash on contact that rings out.
    lift = 0.3 * Math.exp(-5 * u) * Math.abs(Math.sin(9 * u));
    stretch = 1 - 0.22 * Math.exp(-6 * u) * Math.cos(15 * u);
    spread = 1 + 0.1 * Math.exp(-6 * u) * Math.cos(15 * u);
    energize = Math.exp(-u * 2.2);
  }
  return {
    lift,
    spread,
    stretch,
    cacheAlpha: alpha,
    cacheOn: t < MARK.lift || t >= MARK.land,
    heat: heatAt(t),
    reads: readsAt(t),
    energize,
    goalOk: t < MARK.fail || t >= MARK.pass,
  };
}
