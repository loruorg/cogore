/**
 * The figure camera: an orthographic view from above one floor direction. World units are
 * about one view-box unit. x and y lie on the floor, z points up.
 */
export type Vec3 = readonly [number, number, number];
export type Vec2 = readonly [number, number];

export interface Camera {
  /** Floor direction the viewer looks from, in degrees (45 shows the +x and +y faces). */
  readonly azimuth: number;
  /** Height of the eye above the floor plane, in degrees. */
  readonly elevation: number;
  /** View-box units per world unit. */
  readonly scale: number;
  /** Where the world origin lands in the view box. */
  readonly origin: Vec2;
}

interface Basis {
  sinA: number;
  cosA: number;
  sinE: number;
  cosE: number;
}

const bases = new WeakMap<Camera, Basis>();
const RAD = Math.PI / 180;

function basis(camera: Camera): Basis {
  let value = bases.get(camera);
  if (!value) {
    const a = camera.azimuth * RAD;
    const e = camera.elevation * RAD;
    value = { sinA: Math.sin(a), cosA: Math.cos(a), sinE: Math.sin(e), cosE: Math.cos(e) };
    bases.set(camera, value);
  }
  return value;
}

export function camera(options: Partial<Camera> = {}): Camera {
  return {
    azimuth: options.azimuth ?? 45,
    elevation: options.elevation ?? 30,
    scale: options.scale ?? 1,
    origin: options.origin ?? [0, 0],
  };
}

/** World point to view-box point. */
export function project(cam: Camera, [x, y, z]: Vec3): [number, number] {
  const { sinA, cosA, sinE, cosE } = basis(cam);
  const along = x * cosA + y * sinA;
  return [
    cam.origin[0] + (x * sinA - y * cosA) * cam.scale,
    cam.origin[1] + (along * sinE - z * cosE) * cam.scale,
  ];
}

/** Distance toward the viewer. Larger is nearer: paint in ascending order. */
export function depth(cam: Camera, [x, y, z]: Vec3): number {
  const { sinA, cosA, sinE, cosE } = basis(cam);
  return (x * cosA + y * sinA) * cosE + z * sinE;
}

/** The floor direction that points at the viewer. A side face is visible when its normal agrees. */
export function towardViewer(cam: Camera): Vec2 {
  const { sinA, cosA } = basis(cam);
  return [cosA, sinA];
}

/**
 * The floor direction of the light: from the left of the picture and a little from the back,
 * so the left faces are the lightest and the right faces the darkest.
 */
export function lightFloor(cam: Camera): Vec2 {
  const { sinA, cosA } = basis(cam);
  const x = -sinA * 0.9 - cosA * 0.3;
  const y = cosA * 0.9 - sinA * 0.3;
  const length = Math.hypot(x, y);
  return [x / length, y / length];
}

/** The view-box offset of one world unit along `axis`. */
export function screenAxis(cam: Camera, axis: Vec3): [number, number] {
  const a = project(cam, axis);
  const o = project(cam, [0, 0, 0]);
  return [a[0] - o[0], a[1] - o[1]];
}

/** A camera that fits `points` into a view box of `width` x `height` with `pad` around. */
export function fitCamera(
  points: readonly Vec3[],
  width: number,
  height: number,
  options: { pad?: number; azimuth?: number; elevation?: number } = {},
): Camera {
  const pad = options.pad ?? 16;
  const unit = camera({
    ...(options.azimuth === undefined ? {} : { azimuth: options.azimuth }),
    ...(options.elevation === undefined ? {} : { elevation: options.elevation }),
  });
  let minX = Number.POSITIVE_INFINITY;
  let minY = Number.POSITIVE_INFINITY;
  let maxX = Number.NEGATIVE_INFINITY;
  let maxY = Number.NEGATIVE_INFINITY;
  for (const point of points) {
    const [x, y] = project(unit, point);
    minX = Math.min(minX, x);
    maxX = Math.max(maxX, x);
    minY = Math.min(minY, y);
    maxY = Math.max(maxY, y);
  }
  const scale = Math.min((width - 2 * pad) / (maxX - minX), (height - 2 * pad) / (maxY - minY));
  return {
    ...unit,
    scale,
    origin: [width / 2 - ((minX + maxX) / 2) * scale, height / 2 - ((minY + maxY) / 2) * scale],
  };
}

/** A `translate(...)` value that moves a group by a world offset. */
export function shift(cam: Camera, offset: Vec3): string {
  const [x, y] = screenAxis(cam, offset);
  return `translate(${round(x)} ${round(y)})`;
}

/** One decimal, no trailing zero, no negative zero. */
export function round(value: number): string {
  const tenth = Math.round(value * 10) / 10;
  return tenth === 0 ? "0" : String(tenth);
}

/** The camera as a data attribute, so the live code can project world points. */
export function cameraData(cam: Camera): string {
  return [cam.azimuth, cam.elevation, cam.scale, cam.origin[0], cam.origin[1]]
    .map((value) => Math.round(value * 10_000) / 10_000)
    .join(" ");
}

export function cameraFrom(data: string): Camera {
  const [azimuth = 45, elevation = 30, scale = 1, x = 0, y = 0] = data.split(" ").map(Number);
  return { azimuth, elevation, scale, origin: [x, y] };
}
