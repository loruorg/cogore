/**
 * Per-object display state. Each part or link has one slot of six RGBA texels.
 * The GPU, Canvas and SVG renderers read the same values, so gauge updates never rebuild geometry.
 *
 * Texel 0: heat from, heat to, start, duration
 * Texel 1: meter from, meter to (negative: no gauge), start, duration
 * Times are scene milliseconds. NONE marks a time that has not happened.
 * Texel 2: fail start, heal start, queue from, queue to
 * Texel 3: queue start, dim start, undim start, land start
 * Texel 4: center x, center y, drop offset x, drop offset y
 * Texel 5: drop start, lift (0 or 1), 0, 0
 */
export const STATE_TEXELS = 6;
export const STATE_FLOATS = STATE_TEXELS * 4;
export const STATE_WIDTH = 1024;

export const HEAT_UP_MS = 250;
export const HEAT_DOWN_MS = 600;
export const METER_MS = 250;
export const CRACK_MS = 160;
export const DESATURATE_MS = 200;
export const HOP_MS = 90;
export const MAX_HOPS = 6;
export const QUEUE_STEP_MS = 40;
export const QUEUE_SEGMENTS = 8;
export const SETTLE_MS = 320;
export const DROP_MS = 220;
export const SHADOW_MS = 120;
/** Times at or below this value mean "never". Scene time itself starts at 0. */
export const NONE = -1e9;
const never = (time: number) => time <= -1e8;

/** Paint roles. A role tells every renderer which state values change a primitive. */
export const ROLE = {
  none: 0,
  body: 1,
  ink: 2,
  meter: 3,
  crack: 4,
  queue: 5,
  trim: 6,
  trace: 7,
  shadow: 8,
  /** A soft halo whose alpha follows heat. Hidden on a cool part. */
  glow: 9,
  /** The package outline. It turns hot near full load. */
  edge: 10,
  /** The empty load bar. Hidden until the part has a measured gauge. */
  track: 11,
} as const;
export type Role = (typeof ROLE)[keyof typeof ROLE];

export interface NodeStateView {
  readonly data: Float32Array;
  readonly revision: number;
  /** Number of used slots. Only this prefix is uploaded or transferred. */
  readonly slots: number;
}

const clamp01 = (value: number) => Math.max(0, Math.min(1, value));
const smooth = (t: number) => t * t * (3 - 2 * t);
const easeOut = (t: number) => 1 - (1 - t) ** 3;
const at = (slot: number, field: number) => slot * STATE_FLOATS + field;

export function heatValue(data: Float32Array, slot: number, time: number): number {
  const from = data[at(slot, 0)] ?? 0,
    to = data[at(slot, 1)] ?? 0,
    start = data[at(slot, 2)] ?? 0,
    duration = data[at(slot, 3)] ?? 0;
  const t = duration > 0 ? clamp01((time - start) / duration) : 1;
  return from + (to - from) * smooth(t);
}

/** Negative means the part has no measured gauge yet. */
export function meterValue(data: Float32Array, slot: number, time: number): number {
  const to = data[at(slot, 5)] ?? -1;
  if (to < 0) return -1;
  const raw = data[at(slot, 4)] ?? -1,
    from = raw < 0 ? to : raw,
    start = data[at(slot, 6)] ?? 0,
    duration = data[at(slot, 7)] ?? 0;
  const t = duration > 0 ? clamp01((time - start) / duration) : 1;
  return from + (to - from) * easeOut(t);
}

function rise(start: number, end: number, time: number, duration: number) {
  if (never(start)) return 0;
  let value = clamp01((time - start) / duration);
  if (!never(end) && end >= start) value = Math.min(value, 1 - clamp01((time - end) / duration));
  return value;
}

/** 0 for a working part, 1 for a fully desaturated failed part. */
export function failValue(data: Float32Array, slot: number, time: number): number {
  return rise(data[at(slot, 8)] ?? NONE, data[at(slot, 9)] ?? NONE, time, DESATURATE_MS);
}

/** Crack draw progress. Heal runs the same stroke in reverse. */
export function crackValue(data: Float32Array, slot: number, time: number): number {
  return rise(data[at(slot, 8)] ?? NONE, data[at(slot, 9)] ?? NONE, time, CRACK_MS);
}

/** Lit queue segments. A rise is immediate; a drain removes at most one segment per step. */
export function queueValue(data: Float32Array, slot: number, time: number): number {
  const from = data[at(slot, 10)] ?? 0,
    to = data[at(slot, 11)] ?? 0,
    start = data[at(slot, 12)] ?? 0;
  if (to >= from) return to;
  return Math.max(to, from - Math.floor(Math.max(0, time - start) / QUEUE_STEP_MS));
}

/** Caller dimming after a failure, in breadth-first hop order. */
export function dimValue(data: Float32Array, slot: number, time: number): number {
  return rise(data[at(slot, 13)] ?? NONE, data[at(slot, 14)] ?? NONE, time, HOP_MS);
}

/** A placed package settles from 1.04 to 1 with one small undershoot. */
export function settleScale(data: Float32Array, slot: number, time: number): number {
  const start = data[at(slot, 15)] ?? NONE;
  if (never(start)) return 1;
  const u = time - start;
  if (u < 0 || u >= SETTLE_MS) return 1;
  return 1 + 0.04 * Math.exp(-u / 70) * Math.cos((2 * Math.PI * u) / 260);
}

/** Remaining fraction of a released drag offset. Critically damped, no overshoot. */
export function dropValue(data: Float32Array, slot: number, time: number): number {
  const start = data[at(slot, 20)] ?? NONE;
  if (never(start)) return 0;
  const u = clamp01((time - start) / DROP_MS);
  return u >= 1 ? 0 : (1 + 6 * u) * Math.exp(-6 * u) * (1 - u);
}

/** Drag shadow strength: full while lifted, then collapses after release. */
export function shadowValue(data: Float32Array, slot: number, time: number): number {
  if ((data[at(slot, 21)] ?? 0) > 0.5) return 1;
  const start = data[at(slot, 20)] ?? NONE;
  return never(start) ? 0 : 1 - clamp01((time - start) / SHADOW_MS);
}

/** Queue thresholds are logarithmic: 1, 2, 4, 8 ... 128 queued items light 1 to 8 segments. */
export function queueLevel(queued: number): number {
  if (!(queued >= 1)) return 0;
  return Math.min(QUEUE_SEGMENTS, Math.floor(Math.log2(queued)) + 1);
}

/** A deterministic 32-bit hash for display-only seeds. */
export function seedOf(text: string): number {
  let hash = 0x811c9dc5;
  for (let i = 0; i < text.length; i++) {
    hash ^= text.charCodeAt(i);
    hash = Math.imul(hash, 0x01000193);
  }
  return hash >>> 0;
}

/** Five octilinear crack segments across a package, seeded by the part id. */
export function crackPoints(id: string, x: number, y: number, w: number, h: number) {
  let state = seedOf(id) || 1;
  const random = () => {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    return (state >>> 0) / 4294967296;
  };
  const top = y + 10,
    step = (h - 20) / 5;
  let cx = x + w * (0.35 + random() * 0.3);
  const points = [{ x: cx, y: top }];
  for (let i = 0; i < 5; i++) {
    const choice = random();
    let dx = choice < 0.4 ? -step : choice < 0.8 ? step : 0;
    if (cx + dx < x + 24 || cx + dx > x + w - 24) dx = -dx;
    if (cx + dx < x + 24 || cx + dx > x + w - 24) dx = 0;
    cx += dx;
    points.push({ x: cx, y: top + step * (i + 1) });
  }
  return points;
}
