import type { PartGauge } from "@cogore/schema";
import type { SceneIndex } from "../model/scene";
import {
  CRACK_MS,
  DESATURATE_MS,
  DROP_MS,
  failValue,
  HEAT_DOWN_MS,
  HEAT_UP_MS,
  HOP_MS,
  heatValue,
  MAX_HOPS,
  METER_MS,
  meterValue,
  NONE,
  type NodeStateView,
  QUEUE_STEP_MS,
  queueLevel,
  queueValue,
  SETTLE_MS,
  SHADOW_MS,
  STATE_FLOATS,
  STATE_WIDTH,
} from "./node-state";

/**
 * Per-primitive motion from scene time. "march" moves a dash pattern along a stroke: 8 px dash,
 * 6 px gap, one pattern length per `cycle` ms (at least 1200). Reduced motion shows it still.
 * "breathe" is a soft glow for the next action.
 */
export type SceneMotion =
  | { kind: "solder" | "energize"; start: number }
  | { kind: "march"; start: number; cycle: number }
  /** Opacity breathes from 0.3 to 0.8 once per 1.6 s. Reduced motion holds 0.7. */
  | { kind: "breathe"; start: number };
/** March dash and gap in CSS px. */
export const MARCH_DASH = 8;
export const MARCH_GAP = 6;
export interface NodeMotion {
  born: number;
  pads: readonly number[];
}
export const LAND_MS = 90 + 7 * 18;
export const ENERGY_MS = 280 + 200;
/** A link eases to a new brightness in this time. */
export const LINK_MS = 400;
/** One breath of a hint glow. */
export const BREATHE_MS = 1600;
/** Hint glow opacity at scene time `time`. A far time (reduced motion) holds a still value. */
export function breatheAlpha(start: number, time: number) {
  const elapsed = time - start;
  if (elapsed > 1e8 || elapsed < 0) return 0.7;
  return 0.55 - 0.25 * Math.cos((2 * Math.PI * elapsed) / BREATHE_MS);
}

/** "Long ago": an end state that every evaluator reads as finished. */
const DONE = -1e7;
const DEFAULTS = [
  0,
  0,
  NONE,
  0,
  -1,
  -1,
  NONE,
  0,
  NONE,
  NONE,
  0,
  0,
  NONE,
  NONE,
  NONE,
  NONE,
  0,
  0,
  0,
  0,
  NONE,
  0,
  0,
  0,
];

/**
 * Changes create records once. The GPU reads time and the per-object state texture;
 * a steady frame only tests the deadline. Gauge updates write state, never geometry.
 */
export class BoardMotion implements NodeStateView {
  readonly nodes = new Map<string, NodeMotion>();
  /** Energize start per link. -1 means settled. */
  readonly links = new Map<string, number>();
  /** Stable state slot per part or link id. */
  readonly ids = new Map<string, number>();
  data = new Float32Array(STATE_WIDTH * 4);
  revision = 0;
  private free: number[] = [];
  private used = 0;
  /** One-shot motion: land, energize, settle, drop, crack, dim hops, queue drain. */
  private until = 0;
  /** Tweens of measured values: heat and meters. */
  private tweenUntil = 0;
  private readonly origin: number;
  private scene: SceneIndex;
  private readonly failed = new Set<string>();
  private hops = new Map<string, number>();
  constructor(scene: SceneIndex, now: number) {
    this.origin = now;
    this.scene = scene;
    for (const [id, node] of scene.nodes)
      if (node.kind === "part") {
        this.nodes.set(id, this.node(-1));
        this.center(this.allocate(id), node);
      }
    for (const id of scene.links.keys()) {
      this.links.set(id, -1);
      this.allocate(id);
    }
  }
  get slots() {
    return this.used;
  }
  private node(born: number): NodeMotion {
    return {
      born,
      pads: Array.from({ length: 8 }, (_, i) => (born < 0 ? -1 : born + i * 18)),
    };
  }
  private allocate(id: string) {
    const found = this.ids.get(id);
    if (found !== undefined) return found;
    const slot = this.free.pop() ?? this.used++;
    while ((slot + 1) * STATE_FLOATS > this.data.length) {
      const next = new Float32Array(this.data.length * 2);
      next.set(this.data);
      this.data = next;
    }
    this.data.set(DEFAULTS, slot * STATE_FLOATS);
    this.ids.set(id, slot);
    this.revision++;
    return slot;
  }
  private release(id: string) {
    const slot = this.ids.get(id);
    if (slot === undefined) return;
    this.ids.delete(id);
    this.data.set(DEFAULTS, slot * STATE_FLOATS);
    this.free.push(slot);
    this.hops.delete(id);
    this.failed.delete(id);
    this.revision++;
  }
  private set(slot: number, field: number, value: number) {
    const at = slot * STATE_FLOATS + field;
    const rounded = Math.fround(value);
    if (this.data[at] === rounded) return;
    this.data[at] = rounded;
    this.revision++;
  }
  private center(slot: number, node: { x: number; y: number; w: number; h: number }) {
    this.set(slot, 16, node.x + node.w / 2);
    this.set(slot, 17, node.y + node.h / 2);
  }
  /** Slot for a part or link id, or -1. */
  slot(id: string) {
    return this.ids.get(id) ?? -1;
  }
  time(now: number) {
    return now - this.origin;
  }
  /** True while any one-shot motion or value tween still changes pixels. */
  active(now: number) {
    return this.time(now) < Math.max(this.until, this.tweenUntil);
  }
  settled(sceneTime: number) {
    return sceneTime >= Math.max(this.until, this.tweenUntil);
  }
  /** Scene time when current motion ends. Heat and meter tweens are included on request. */
  deadline(tweens = true) {
    return Math.max(this.until, tweens ? this.tweenUntil : 0);
  }
  /** Highest displayed heat at this scene time. */
  hottest(sceneTime: number) {
    let value = 0;
    for (const [id] of this.nodes) {
      const slot = this.ids.get(id);
      if (slot !== undefined) value = Math.max(value, heatValue(this.data, slot, sceneTime));
    }
    return value;
  }
  /** Scene time when every part is at or below this heat, if no gauge changes. */
  coolAt(threshold: number) {
    let end = 0;
    for (const [id] of this.nodes) {
      const slot = this.ids.get(id);
      if (slot === undefined) continue;
      const at = slot * STATE_FLOATS;
      const to = this.data[at + 1] ?? 0,
        start = this.data[at + 2] ?? 0,
        duration = this.data[at + 3] ?? 0;
      if (to > threshold) return Infinity;
      if ((this.data[at] ?? 0) > threshold) end = Math.max(end, start + duration);
    }
    return end;
  }
  /** Apply scene changes. Returns the ids of parts that landed now. */
  sync(scene: SceneIndex, wall: number): string[] {
    const now = this.time(wall);
    const born: string[] = [];
    this.scene = scene;
    for (const id of this.nodes.keys())
      if (scene.nodes.get(id)?.kind !== "part") {
        this.nodes.delete(id);
        this.release(id);
      }
    for (const id of this.links.keys())
      if (!scene.links.has(id)) {
        this.links.delete(id);
        this.release(id);
      }
    for (const [id, node] of scene.nodes) {
      if (node.kind !== "part") continue;
      if (!this.nodes.has(id)) {
        born.push(id);
        this.nodes.set(id, this.node(now));
        const slot = this.allocate(id);
        this.set(slot, 15, now);
        this.until = Math.max(this.until, now + Math.max(LAND_MS, SETTLE_MS));
      }
      this.center(this.allocate(id), node);
    }
    for (const [id, link] of scene.links) {
      this.allocate(id);
      if (this.links.has(id)) continue;
      if (link.cut) {
        this.links.set(id, -1);
        continue;
      }
      let start = now;
      for (const nodeId of [link.from.node, link.to.node]) {
        const born = this.nodes.get(nodeId)?.born ?? -1;
        if (born >= 0) start = Math.max(start, born + LAND_MS);
      }
      this.links.set(id, start);
      this.until = Math.max(this.until, start + ENERGY_MS);
    }
    if (this.failed.size) this.dim(now, false);
    this.refresh();
    return born;
  }
  gauges(metrics: ReadonlyMap<string, PartGauge>, wall: number, immediate = false) {
    const now = this.time(wall);
    let failures = false;
    for (const [id, gauge] of metrics) {
      const slot = this.ids.get(id);
      if (slot === undefined || !this.nodes.has(id)) continue;
      const at = slot * STATE_FLOATS;
      const to = Math.max(0, Math.min(1, gauge.cpu / 255));
      const measured = (this.data[at + 5] ?? -1) >= 0;
      if (this.data[at + 1] !== Math.fround(to) || !measured) {
        const from = measured ? heatValue(this.data, slot, now) : to;
        const duration = immediate || !measured ? 0 : to > from ? HEAT_UP_MS : HEAT_DOWN_MS;
        this.set(slot, 0, from);
        this.set(slot, 1, to);
        this.set(slot, 2, now);
        this.set(slot, 3, duration);
        this.tweenUntil = Math.max(this.tweenUntil, now + duration);
      }
      if (this.data[at + 5] !== Math.fround(to)) {
        const from = measured ? meterValue(this.data, slot, now) : to;
        const duration = immediate || !measured ? 0 : METER_MS;
        this.set(slot, 4, from);
        this.set(slot, 5, to);
        this.set(slot, 6, now);
        this.set(slot, 7, duration);
        this.tweenUntil = Math.max(this.tweenUntil, now + duration);
      }
      const failed = gauge.state === "failed";
      if (failed !== this.failed.has(id)) {
        failures = true;
        if (failed) {
          this.failed.add(id);
          // A heal that is still running reverses from its displayed point.
          const shown = failValue(this.data, slot, now);
          this.set(slot, 8, immediate ? DONE : now - shown * DESATURATE_MS);
          this.set(slot, 9, NONE);
        } else {
          this.failed.delete(id);
          if (immediate) {
            this.set(slot, 8, NONE);
            this.set(slot, 9, NONE);
          } else this.set(slot, 9, now);
        }
        if (!immediate) this.until = Math.max(this.until, now + Math.max(CRACK_MS, DESATURATE_MS));
      }
      const level = queueLevel(gauge.queue ?? 0);
      if ((this.data[at + 11] ?? 0) !== level) {
        const from = immediate ? level : queueValue(this.data, slot, now);
        this.set(slot, 10, from);
        this.set(slot, 11, level);
        this.set(slot, 12, now);
        if (from > level) this.until = Math.max(this.until, now + (from - level) * QUEUE_STEP_MS);
      }
    }
    if (failures) this.dim(now, immediate);
    this.refresh();
  }
  /**
   * Busy links grow brighter. `loads` maps a link id to 0 (idle) to 1 (very busy); a link
   * without a value goes back to idle. The value lives in the heat fields of the link slot.
   */
  linkLoads(loads: ReadonlyMap<string, number>, wall: number, immediate = false) {
    const now = this.time(wall);
    for (const id of this.links.keys()) {
      const slot = this.ids.get(id);
      if (slot === undefined) continue;
      const at = slot * STATE_FLOATS;
      const to = Math.fround(Math.max(0, Math.min(1, loads.get(id) ?? 0)));
      if (this.data[at + 1] === to) continue;
      const from = immediate ? to : heatValue(this.data, slot, now);
      const duration = immediate ? 0 : LINK_MS;
      this.set(slot, 0, from);
      this.set(slot, 1, to);
      this.set(slot, 2, now);
      this.set(slot, 3, duration);
      this.tweenUntil = Math.max(this.tweenUntil, now + duration);
    }
  }
  /** Callers of failed parts dim in breadth-first order. A heal undims outward. */
  private dim(now: number, immediate: boolean) {
    const next = new Map<string, number>();
    const depth = new Map<string, number>();
    const queue: string[] = [];
    for (const id of this.failed) {
      depth.set(id, 0);
      queue.push(id);
    }
    for (let i = 0; i < queue.length; i++) {
      const id = queue[i] ?? "";
      const d = depth.get(id) ?? 0;
      if (d >= MAX_HOPS) continue;
      for (const linkId of this.scene.adjacency.get(id) ?? []) {
        const link = this.scene.links.get(linkId);
        if (!link || link.cut || link.to.node !== id) continue;
        if (!next.has(linkId) || (next.get(linkId) ?? 0) > d) next.set(linkId, d);
        const caller = link.from.node;
        if (depth.has(caller)) continue;
        depth.set(caller, d + 1);
        next.set(caller, d + 1);
        queue.push(caller);
      }
    }
    let last = 0;
    for (const [id, hop] of next) {
      const slot = this.ids.get(id);
      if (slot === undefined) continue;
      const at = slot * STATE_FLOATS;
      const lit = !this.hops.has(id) || (this.data[at + 14] ?? NONE) >= (this.data[at + 13] ?? 0);
      if (lit) {
        this.set(slot, 13, immediate ? DONE : now + hop * HOP_MS);
        this.set(slot, 14, NONE);
        last = Math.max(last, hop);
      }
    }
    for (const [id, hop] of this.hops) {
      if (next.has(id)) continue;
      const slot = this.ids.get(id);
      if (slot === undefined) continue;
      if (immediate) {
        this.set(slot, 13, NONE);
        this.set(slot, 14, NONE);
      } else {
        this.set(slot, 14, now + hop * HOP_MS);
        last = Math.max(last, hop);
      }
    }
    this.hops = next;
    if (!immediate) this.until = Math.max(this.until, now + (last + 1) * HOP_MS);
  }
  /** Lift parts under a drag: a 1 px offset and the drag shadow. */
  lift(ids: Iterable<string>, lifted: boolean) {
    for (const id of ids) {
      const slot = this.ids.get(id);
      if (slot !== undefined && this.nodes.has(id)) this.set(slot, 21, lifted ? 1 : 0);
    }
  }
  /** A released part eases from its shown place to its stored place. */
  drop(offsets: ReadonlyMap<string, { dx: number; dy: number }>, wall: number) {
    const now = this.time(wall);
    for (const [id, offset] of offsets) {
      const slot = this.ids.get(id);
      if (slot === undefined || !this.nodes.has(id)) continue;
      this.set(slot, 18, offset.dx);
      this.set(slot, 19, offset.dy);
      this.set(slot, 20, now);
      this.set(slot, 21, 0);
    }
    this.until = Math.max(this.until, now + Math.max(DROP_MS, SHADOW_MS));
  }
  private refresh() {
    let until = 0,
      tweens = 0;
    for (const [id, state] of this.nodes) {
      for (const at of state.pads) if (at >= 0) until = Math.max(until, at + 90 + 120);
      const slot = this.ids.get(id);
      if (slot === undefined) continue;
      const at = slot * STATE_FLOATS;
      // Measured tweens end where their latest record ends. A replaced tween no longer counts.
      tweens = Math.max(
        tweens,
        (this.data[at + 2] ?? 0) + (this.data[at + 3] ?? 0),
        (this.data[at + 6] ?? 0) + (this.data[at + 7] ?? 0),
      );
    }
    for (const id of this.links.keys()) {
      const slot = this.ids.get(id);
      if (slot === undefined) continue;
      const at = slot * STATE_FLOATS;
      tweens = Math.max(tweens, (this.data[at + 2] ?? 0) + (this.data[at + 3] ?? 0));
    }
    this.tweenUntil = tweens;
    for (const at of this.links.values()) if (at >= 0) until = Math.max(until, at + ENERGY_MS);
    this.until = Math.max(until, this.until);
  }
  /** Jump to end states. Pausing settles measured tweens; reduced motion settles everything. */
  finish(tweensOnly = false) {
    for (const slot of this.ids.values()) {
      const at = slot * STATE_FLOATS;
      this.set(slot, 0, this.data[at + 1] ?? 0);
      this.set(slot, 3, 0);
      this.set(slot, 4, this.data[at + 5] ?? -1);
      this.set(slot, 7, 0);
    }
    this.tweenUntil = 0;
    if (tweensOnly) return;
    this.until = 0;
    for (const [id, slot] of this.ids) {
      const at = slot * STATE_FLOATS;
      this.set(slot, 10, this.data[at + 11] ?? 0);
      this.set(slot, 15, NONE);
      this.set(slot, 20, NONE);
      this.set(slot, 21, 0);
      if (this.failed.has(id)) this.set(slot, 8, DONE);
      else {
        this.set(slot, 8, NONE);
        this.set(slot, 9, NONE);
      }
      if (this.hops.has(id)) this.set(slot, 13, DONE);
      else this.set(slot, 13, NONE);
      this.set(slot, 14, NONE);
    }
    for (const [id, state] of this.nodes)
      if (state.pads.some((at) => at >= 0))
        this.nodes.set(id, { ...state, pads: state.pads.map(() => -1) });
    for (const id of this.links.keys()) this.links.set(id, -1);
  }
}
