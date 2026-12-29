import { cameraFlightMs } from "../../../ui/src/motion";
import type { Point } from "../doc/schema";
import type { BoardModel, Camera } from "../model/board";
import type { Rect } from "../model/scene";
import { reducedMotion } from "../render/reduced-motion";

export function screenToWorld(point: Point, camera: Camera): Point {
  return { x: (point.x - camera.x) / camera.zoom, y: (point.y - camera.y) / camera.zoom };
}
/** World units to CSS px of the board. */
export function worldToScreen(point: Point, camera: Camera): Point {
  return { x: point.x * camera.zoom + camera.x, y: point.y * camera.zoom + camera.y };
}
/**
 * Rect of a part, note or zone in CSS px, at the current camera. The rect is relative to the
 * board element; pass the board element to get viewport coordinates for a fixed popover.
 */
export function nodeScreenRect(
  model: BoardModel,
  id: string,
  host?: Pick<Element, "getBoundingClientRect">,
): Rect | null {
  const node = model.scene.nodes.get(id);
  if (!node) return null;
  const camera = model.camera.peek();
  const origin = host?.getBoundingClientRect() ?? { left: 0, top: 0 };
  return {
    x: node.x * camera.zoom + camera.x + origin.left,
    y: node.y * camera.zoom + camera.y + origin.top,
    w: node.w * camera.zoom,
    h: node.h * camera.zoom,
  };
}
export const MIN_ZOOM = 0.1;
export const MAX_ZOOM = 4;
export function zoomAt(camera: Camera, point: Point, zoom: number): Camera {
  const world = screenToWorld(point, camera),
    next = Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, zoom));
  return { x: point.x - world.x * next, y: point.y - world.y * next, zoom: next };
}
export function frameBounds(
  bounds: Rect | null,
  width: number,
  height: number,
  padding = 48,
): Camera {
  if (!bounds) return { x: width / 2, y: height / 2, zoom: 1 };
  const zoom = Math.max(
    0.1,
    Math.min(
      1.5,
      (width - padding * 2) / Math.max(bounds.w, 1),
      (height - padding * 2) / Math.max(bounds.h, 1),
    ),
  );
  return {
    x: (width - bounds.w * zoom) / 2 - bounds.x * zoom,
    y: (height - bounds.h * zoom) / 2 - bounds.y * zoom,
    zoom,
  };
}

/** Flight time for a camera move. The design token owns the curve. */
export const flightMs = cameraFlightMs;

/** cubic-bezier(0.65, 0, 0.35, 1), the in-out curve for camera flights. */
export function easeInOut(t: number) {
  const x = Math.max(0, Math.min(1, t));
  // Solve the bezier x(u) = t with a few Newton steps, then evaluate y(u).
  let u = x;
  for (let i = 0; i < 6; i++) {
    const bx = 3 * (1 - u) * (1 - u) * u * 0.65 + 3 * (1 - u) * u * u * 0.35 + u * u * u;
    const dx =
      3 * (1 - u) * (1 - u) * 0.65 + 6 * (1 - u) * u * (0.35 - 0.65) + 3 * u * u * (1 - 0.35);
    if (Math.abs(dx) < 1e-6) break;
    u = Math.max(0, Math.min(1, u - (bx - x) / dx));
  }
  return 3 * (1 - u) * u * u + u * u * u;
}

/** Zoom interpolates on a log scale, so a flight feels even at every scale. */
export function cameraBetween(from: Camera, to: Camera, t: number, width = 0, height = 0): Camera {
  const zoom = from.zoom * (to.zoom / from.zoom) ** t;
  // Interpolate the world point at the view center, then rebuild the camera for that zoom.
  const cx = width / 2,
    cy = height / 2;
  const a = screenToWorld({ x: cx, y: cy }, from),
    b = screenToWorld({ x: cx, y: cy }, to);
  const world = { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t };
  return { x: cx - world.x * zoom, y: cy - world.y * zoom, zoom };
}

interface CameraMotion {
  frame: number;
  written: Camera | undefined;
  resolve: (() => void) | undefined;
  stop?: () => void;
  /** Final camera of a flight, so repeated zoom presses compound from it. */
  target?: Camera;
  /** Wheel zoom goal and anchor while a wheel glide runs. */
  wheel?: number;
  anchor?: Point;
}
const motions = new WeakMap<BoardModel, CameraMotion>();

/** End any camera flight, glide or wheel zoom at once, at its current value. */
export function stopCamera(model: BoardModel) {
  const motion = motions.get(model);
  if (!motion) return;
  motions.delete(model);
  cancelAnimationFrame(motion.frame);
  motion.stop?.();
  motion.resolve?.();
}

/**
 * Run a camera animation on animation frames. It stops when any other code writes the camera,
 * so input always wins.
 */
function animate(
  model: BoardModel,
  step: (now: number, current: Camera) => Camera | null,
  stop?: () => void,
): Promise<void> {
  stopCamera(model);
  if (typeof requestAnimationFrame !== "function") return Promise.resolve();
  return new Promise<void>((resolve) => {
    const motion: CameraMotion = {
      frame: 0,
      written: undefined,
      resolve,
      ...(stop ? { stop } : {}),
    };
    motions.set(model, motion);
    const tick = (now: number) => {
      if (motions.get(model) !== motion) return;
      const current = model.camera.peek();
      if (motion.written && current !== motion.written) {
        // Someone else moved the camera: input interrupts the flight.
        stopCamera(model);
        return;
      }
      const next = step(now, current);
      if (!next) {
        motions.delete(model);
        resolve();
        return;
      }
      motion.written = next;
      model.camera.value = next;
      motion.frame = requestAnimationFrame(tick);
    };
    motion.frame = requestAnimationFrame(tick);
  });
}

export interface FlightOptions {
  /** Flight time in ms. The default follows distance: 300 to 700 ms. */
  duration?: number;
  /** View size in CSS px, for the flight time and the zoom anchor. */
  width?: number;
  height?: number;
  /** Jump at once. Reduced motion always jumps. */
  instant?: boolean;
}

/** Fly the camera to `target` with the in-out curve. Any input stops it at once. */
export function flyTo(model: BoardModel, target: Camera, options: FlightOptions = {}) {
  const from = model.camera.peek();
  const width = options.width ?? 0,
    height = options.height ?? 0;
  if (options.instant || reducedMotion()) {
    stopCamera(model);
    model.camera.value = target;
    return Promise.resolve();
  }
  const a = screenToWorld({ x: width / 2, y: height / 2 }, from),
    b = screenToWorld({ x: width / 2, y: height / 2 }, target);
  const distance =
    Math.hypot(a.x - b.x, a.y - b.y) * Math.min(from.zoom, target.zoom) +
    Math.abs(Math.log2(target.zoom / from.zoom)) * Math.max(width, 1);
  const duration = options.duration ?? flightMs(distance, width || 1000);
  let begin: number | undefined;
  return animate(model, (now) => {
    begin ??= now;
    const t = Math.min(1, (now - begin) / Math.max(1, duration));
    if (t >= 1) {
      model.camera.value = target;
      return null;
    }
    return cameraBetween(from, target, easeInOut(t), width, height);
  });
}

/** Animated fit of the whole board, or of `bounds`, into a view of this size. */
export function flyToFit(
  model: BoardModel,
  width: number,
  height: number,
  padding = 48,
  options: FlightOptions = {},
) {
  return flyTo(model, frameBounds(model.scene.bounds(), width, height, padding), {
    ...options,
    width,
    height,
  });
}

/** Animated zoom by a factor around a screen point (the view center by default). */
export function zoomBy(
  model: BoardModel,
  factor: number,
  width: number,
  height: number,
  anchor: Point = { x: width / 2, y: height / 2 },
  options: FlightOptions = {},
) {
  const motion = motions.get(model);
  // Repeated presses compound from the target, not from a half-finished flight.
  const base = motion?.target ?? model.camera.peek();
  const target = zoomAt(base, anchor, base.zoom * factor);
  const flight = flyTo(model, target, { duration: 220, ...options, width, height });
  const next = motions.get(model);
  if (next) next.target = target;
  return flight;
}

/**
 * Pan glide after a release. Velocity is CSS px per ms; it decays 0.94 per 16.7 ms and
 * stops under 0.05 px per ms.
 */
export function glide(model: BoardModel, velocity: Point) {
  if (reducedMotion() || Math.hypot(velocity.x, velocity.y) < 0.05) return Promise.resolve();
  let vx = velocity.x,
    vy = velocity.y,
    last: number | undefined;
  return animate(model, (now, current) => {
    const dt = last === undefined ? 16.7 : Math.min(50, now - last);
    last = now;
    const decay = 0.94 ** (dt / 16.7);
    vx *= decay;
    vy *= decay;
    if (Math.hypot(vx, vy) < 0.05) return null;
    return { ...current, x: current.x + vx * dt, y: current.y + vy * dt };
  });
}

/**
 * Smooth wheel zoom: each wheel step moves a target zoom; the camera follows it with a short
 * exponential approach around the latest pointer anchor.
 */
export function wheelZoom(model: BoardModel, anchor: Point, factor: number) {
  const motion = motions.get(model);
  const target = Math.max(
    MIN_ZOOM,
    Math.min(MAX_ZOOM, (motion?.wheel ?? model.camera.peek().zoom) * factor),
  );
  if (reducedMotion()) {
    stopCamera(model);
    model.camera.value = zoomAt(model.camera.peek(), anchor, target);
    return;
  }
  if (motion?.wheel !== undefined) {
    motion.wheel = target;
    motion.anchor = anchor;
    return;
  }
  let last: number | undefined;
  void animate(model, (now, current) => {
    const state = motions.get(model);
    const goal = state?.wheel ?? target,
      point = state?.anchor ?? anchor;
    const dt = last === undefined ? 16.7 : Math.min(50, now - last);
    last = now;
    const k = 1 - Math.exp(-dt / 60);
    const zoom = current.zoom * (goal / current.zoom) ** k;
    if (Math.abs(Math.log(goal / zoom)) < 0.002) {
      model.camera.value = zoomAt(current, point, goal);
      return null;
    }
    return zoomAt(current, point, zoom);
  });
  const next = motions.get(model);
  if (next) {
    next.wheel = target;
    next.anchor = anchor;
  }
}
