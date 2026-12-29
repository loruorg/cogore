import type { Span } from "@cogore/schema";
import { type DisplayVersion, decodeLatencyNs } from "@cogore/schema/display-latency";
import type { Point } from "../doc/schema";
import type { BoardModel } from "../model/board";
import type { SceneIndex, SceneNode } from "../model/scene";
import { type DragPreview, displayRoute, previewNodes } from "./display-geometry";
import type { BoardColors, Primitive } from "./scene";
import { TrafficStreams } from "./traffic-streams";

/** The renderer borrows C-09 views only inside onFrame. It retains no worker buffer. */
interface Section {
  readonly count: number;
  readonly bytes: DataView;
}
export interface TrafficFrame {
  readonly version: DisplayVersion;
  readonly epoch: number;
  readonly sequence: number;
  readonly timeOrigin: number;
  readonly time: number;
  readonly complete: boolean;
  readonly pulses: Section;
  readonly groups: Section;
  readonly densities: Section;
  readonly links?: Section;
}
export interface TrafficLayout {
  readonly epoch: number;
  readonly revision: number;
  readonly connectionIds: readonly string[];
}
export interface TrafficSource {
  onFrame(listener: (frame: TrafficFrame, layout: TrafficLayout) => void): () => void;
}
export const PULSE_CAPACITY = 32_768;
export const PULSE_FLOATS = 12;
export const TRACE_TEXTURE_WIDTH = 1024;
const spanReferenceMs: Record<Span, number> = {
  chip: 0.000001,
  node: 0.0001,
  rack: 0.001,
  datacenter: 0.001,
  region: 1,
  planet: 1,
};
function referenceMs(span: Span) {
  const reference = spanReferenceMs[span];
  if (typeof reference !== "number") throw new TypeError("Unsupported traffic span.");
  return reference;
}
/** Transport latency enters in ms; the span sets its physical reference time. */
export const pulseTravelMs = (latencyMs: number, span: Span = "region") =>
  Math.max(
    260,
    Math.min(2000, 320 * (1 + Math.log10(1 + Math.max(0, latencyMs) / referenceMs(span)))),
  );

/** Stream load from attempts/s on a log scale: 0 for idle, about 1 at 10,000/s. */
export function streamLoad(rate: number) {
  return rate > 0 ? Math.max(0.05, Math.min(1, Math.log10(1 + rate) / 4)) : 0;
}

/** Headers: point offset, point count, world length, enabled. Points: x, y, distance, 0. */
export class TrafficTraces {
  data = new Float32Array(TRACE_TEXTURE_WIDTH * 4);
  bounds = new Float32Array(TRACE_TEXTURE_WIDTH * 4);
  dataRows = new Float64Array(1);
  boundsRows = new Float64Array(1);
  private paths: (readonly Point[])[] = [];
  private capacities = new Uint32Array(0);
  private modelScene: SceneIndex | undefined;
  private modelRevision = -1;
  private modelIds: readonly string[] | undefined;
  private readonly modelPaths: Point[][] = [];
  private readonly modelEnabled: boolean[] = [];
  private modelObstacles: SceneNode[] = [];
  private readonly displayObstacles: { x: number; y: number; w: number; h: number }[] = [];
  private modelFading = "";
  private fadingKey(count: number, fading?: (link: number) => boolean) {
    if (!fading) return "";
    let key = "";
    for (let i = 0; i < count; i++) if (fading(i)) key += `${i},`;
    return key;
  }
  revision = 0;
  topologyRevision = 0;
  sizeRevision = 0;
  count = 0;
  sizes = new Float32Array(0);
  obstacles: readonly { x: number; y: number; w: number; h: number }[] = [];
  readonly sample = { x: 0, y: 0, dx: 1, dy: 0 };
  build(paths: readonly (readonly Point[])[], enabled: readonly boolean[] = []) {
    this.topologyRevision++;
    this.count = paths.length;
    this.paths = paths.slice();
    // Small preview routes fit without reallocating the retained path texture during a drag.
    this.capacities = Uint32Array.from(paths, (path) => Math.max(8, path.length));
    this.sizes = new Float32Array(paths.length).fill(88);
    this.sizeRevision++;
    const size = this.capacities.reduce((sum, capacity) => sum + capacity, paths.length);
    this.data = new Float32Array(
      Math.max(1, Math.ceil(size / TRACE_TEXTURE_WIDTH)) * TRACE_TEXTURE_WIDTH * 4,
    );
    this.bounds = new Float32Array(
      Math.max(1, Math.ceil(paths.length / TRACE_TEXTURE_WIDTH)) * TRACE_TEXTURE_WIDTH * 4,
    );
    this.dataRows = new Float64Array(this.data.length / (TRACE_TEXTURE_WIDTH * 4));
    this.boundsRows = new Float64Array(this.bounds.length / (TRACE_TEXTURE_WIDTH * 4));
    this.revision++;
    this.dataRows.fill(this.revision);
    this.boundsRows.fill(this.revision);
    let offset = paths.length;
    for (let link = 0; link < paths.length; link++) {
      this.data[link * 4] = offset;
      this.write(link, paths[link] ?? [], enabled[link] !== false);
      offset += this.capacities[link] ?? 0;
    }
  }
  private write(link: number, points: readonly Point[], enabled: boolean) {
    const first = this.data[link * 4] ?? 0;
    let length = 0,
      minX = Infinity,
      minY = Infinity,
      maxX = -Infinity,
      maxY = -Infinity;
    if (this.data[link * 4 + 1] !== points.length) this.topologyRevision++;
    this.data[link * 4 + 1] = points.length;
    for (let i = 0; i < points.length; i++) {
      const point = points[i],
        previous = points[i - 1];
      if (!point) continue;
      minX = Math.min(minX, point.x);
      minY = Math.min(minY, point.y);
      maxX = Math.max(maxX, point.x);
      maxY = Math.max(maxY, point.y);
      if (previous) length += Math.hypot(point.x - previous.x, point.y - previous.y);
      const at = (first + i) * 4;
      this.data[at] = point.x;
      this.data[at + 1] = point.y;
      this.data[at + 2] = length;
      this.data[at + 3] = 0;
    }
    this.data[link * 4 + 2] = length;
    this.data[link * 4 + 3] = points.length > 1 && enabled ? 1 : 0;
    this.bounds[link * 4] = points.length ? minX : 0;
    this.bounds[link * 4 + 1] = points.length ? minY : 0;
    this.bounds[link * 4 + 2] = points.length ? maxX : 0;
    this.bounds[link * 4 + 3] = points.length ? maxY : 0;
    const headerRow = Math.floor(link / TRACE_TEXTURE_WIDTH);
    this.dataRows[headerRow] = this.boundsRows[headerRow] = this.revision;
    for (
      let row = Math.floor(first / TRACE_TEXTURE_WIDTH);
      row <= Math.floor((first + points.length - 1) / TRACE_TEXTURE_WIDTH);
      row++
    )
      this.dataRows[row] = this.revision;
  }
  update(paths: readonly (readonly Point[])[], enabled: readonly boolean[] = []) {
    if (paths.length !== this.count) {
      this.build(paths, enabled);
      return;
    }
    let changed = false;
    for (let link = 0; link < paths.length; link++) {
      const points = paths[link] ?? [],
        active = points.length > 1 && enabled[link] !== false;
      if (points.length > (this.capacities[link] ?? 0)) {
        this.build(paths, enabled);
        return;
      }
      if (points === this.paths[link] && this.data[link * 4 + 3] === Number(active)) continue;
      if (!changed) this.revision++;
      changed = true;
      this.write(link, points, active);
      this.paths[link] = points;
    }
  }
  /**
   * Build display paths for the layout ids. `fading` keeps the last path of a removed link
   * while its marks fade out.
   */
  fromModel(
    model: BoardModel,
    ids: readonly string[],
    preview?: DragPreview,
    fading?: (link: number) => boolean,
  ) {
    const revision = model.scene.revision.peek();
    const moving = previewNodes(model.scene, preview);
    const changed =
      this.modelScene !== model.scene ||
      this.modelRevision !== revision ||
      this.modelIds !== ids ||
      this.modelFading !== this.fadingKey(ids.length, fading);
    if (changed) {
      this.modelScene = model.scene;
      this.modelRevision = revision;
      this.modelIds = ids;
      this.modelFading = this.fadingKey(ids.length, fading);
      this.modelPaths.length = this.modelEnabled.length = ids.length;
      this.modelObstacles = [...model.scene.nodes.values()].filter((node) => node.kind === "part");
      this.displayObstacles.length = this.modelObstacles.length;
      for (let i = 0; i < ids.length; i++) {
        const link = model.scene.links.get(ids[i] ?? "");
        this.modelEnabled[i] = (!!link && !link.cut) || (!link && !!fading?.(i));
      }
    }
    for (let i = 0; i < this.modelObstacles.length; i++) {
      const node = this.modelObstacles[i];
      if (!node) continue;
      let bounds = this.displayObstacles[i];
      if (!bounds) this.displayObstacles[i] = bounds = { x: 0, y: 0, w: 0, h: 0 };
      const moved = moving.has(node.id);
      bounds.x = node.x + (moved ? (preview?.dx ?? 0) : 0);
      bounds.y = node.y + (moved ? (preview?.dy ?? 0) : 0);
      bounds.w = node.w;
      bounds.h = node.h;
    }
    this.obstacles = this.displayObstacles;
    for (let i = 0; i < ids.length; i++) {
      const id = ids[i] ?? "";
      this.modelPaths[i] =
        !model.scene.links.has(id) && this.modelEnabled[i]
          ? ((this.paths[i] as Point[] | undefined) ?? [])
          : displayRoute(model.scene, id, preview, moving);
    }
    const previousSizes = this.sizes;
    this.update(this.modelPaths, this.modelEnabled);
    if (!changed && previousSizes === this.sizes) return;
    for (let i = 0; i < ids.length; i++) {
      const link = model.scene.links.get(ids[i] ?? "");
      const from = link && model.scene.nodes.get(link.from.node);
      const to = link && model.scene.nodes.get(link.to.node);
      if (from && to) {
        const size = Math.fround(Math.min(from.w, from.h, to.w, to.h));
        if (this.sizes[i] !== size) {
          this.sizes[i] = size;
          this.sizeRevision++;
        }
      }
    }
  }
  at(link: number, fraction: number) {
    const offset = this.data[link * 4] ?? 0,
      count = this.data[link * 4 + 1] ?? 0;
    const distance = (this.data[link * 4 + 2] ?? 0) * Math.max(0, Math.min(1, fraction));
    let low = 1,
      high = count - 1;
    while (low < high) {
      const middle = (low + high) >>> 1;
      if ((this.data[(offset + middle) * 4 + 2] ?? 0) < distance) low = middle + 1;
      else high = middle;
    }
    const a = (offset + Math.max(0, low - 1)) * 4,
      b = (offset + low) * 4;
    const dx = (this.data[b] ?? 0) - (this.data[a] ?? 0),
      dy = (this.data[b + 1] ?? 0) - (this.data[a + 1] ?? 0);
    const length = Math.hypot(dx, dy) || 1;
    const t = Math.max(0, Math.min(1, (distance - (this.data[a + 2] ?? 0)) / length));
    this.sample.x = (this.data[a] ?? 0) + dx * t;
    this.sample.y = (this.data[a + 1] ?? 0) + dy * t;
    this.sample.dx = dx / length;
    this.sample.dy = dy / length;
    return this.sample;
  }
}

/** Display time advances only while running and visible. Existing marks keep their speed. */
export class Traffic {
  private span: Span = "region";
  constructor(span: Span = "region") {
    this.setSpan(span);
  }
  setSpan(span: Span = "region") {
    referenceMs(span);
    this.span = span;
  }
  readonly data = new Float32Array(PULSE_CAPACITY * PULSE_FLOATS);
  readonly traces = new TrafficTraces();
  readonly rates = new Map<number, number>();
  /** The part of each link rate that reads data. */
  readonly readRates = new Map<number, number>();
  /**
   * Per link: sampled spawns per display second, load, utilization, travel ms.
   * Load is log10(1 + attempts/s) / 4, so 10, 100, 1,000 and 10,000/s read as distinct steps.
   * A negative load marks a removed link whose marks fade out.
   */
  readonly streamData = new Float32Array(65_536 * 4);
  /** Display time before which a new link spawns no marks (its energize head is still running). 0: none. */
  readonly readyAt = new Float64Array(65_536);
  /** World rectangle (x, y, w, h) that hides traffic under a lifted placement ghost. */
  occluder: [number, number, number, number] = [0, 0, 0, 0];
  /** Display time when a removed link stops fading. 0 means not fading. */
  readonly fadeUntil = new Float64Array(65_536);
  private readonly sparse = new Uint32Array(65_536);
  readonly streams = new TrafficStreams();
  streamRevision = 0;
  private readonly spawnCounts = new Uint32Array(65_536);
  private spawnWindow = 0;
  private readonly returns = new Map<number, number>();
  private readonly retries = new Map<number, number>();
  layout: TrafficLayout | undefined;
  revision = 0;
  writes = 0;
  resetRevision = 0;
  count = 0;
  head = 0;
  dropped = 0;
  now = 0;
  running = false;
  visible = true;
  speed = 1;
  lastWall = 0;
  lastSequence = -1;
  lastSimulation = 0;
  latestEnd = 0;
  advance(wall: number) {
    if (this.running && this.visible) this.now += Math.max(0, wall - this.lastWall);
    this.lastWall = wall;
    return this.now;
  }
  control(running: boolean, speed: number, wall: number) {
    this.advance(wall);
    this.running = running;
    this.speed = Math.max(0.25, Math.min(16, speed));
  }
  visibility(visible: boolean, wall: number) {
    this.advance(wall);
    this.visible = visible;
  }
  clear() {
    this.readyAt.fill(0);
    this.fadeUntil.fill(0);
    this.sparse.fill(0);
    this.data.fill(0);
    this.writes = 0;
    this.resetRevision++;
    this.count = this.head = this.now = this.latestEnd = this.dropped = 0;
    this.lastSequence = -1;
    this.lastSimulation = 0;
    this.returns.clear();
    this.retries.clear();
    this.rates.clear();
    this.readRates.clear();
    this.streamData.fill(0);
    this.spawnCounts.fill(0);
    this.spawnWindow = 0;
    this.streams.clear();
    this.streamRevision++;
    this.revision++;
  }
  /** True while a removed link still shows fading marks. */
  fading(link: number) {
    return (this.fadeUntil[link] ?? 0) > this.now;
  }
  /**
   * Fade marks on links that left the board. Marks on other links keep moving. A paused
   * board cannot fade, so its removed marks end at once.
   */
  retain(ids: ReadonlySet<string> | { has(id: string): boolean }) {
    const layout = this.layout;
    if (!layout) return false;
    let changed = false;
    for (let link = 0; link < layout.connectionIds.length; link++) {
      if (ids.has(layout.connectionIds[link] ?? "") || this.fadeUntil[link]) continue;
      changed = true;
      if (this.running && this.visible) {
        this.fadeUntil[link] = this.now + 150;
        this.streamData[link * 4 + 1] = -1;
      } else this.end(link);
    }
    if (changed) {
      this.streamRevision++;
      this.revision++;
    }
    return changed;
  }
  private end(link: number) {
    this.fadeUntil[link] = 0;
    this.streamData[link * 4] = this.streamData[link * 4 + 1] = 0;
    for (let i = 0; i < this.count; i++) {
      const slot = i * PULSE_FLOATS;
      if (this.data[slot] === link && (this.data[slot + 8] ?? 0) > this.now)
        this.data[slot + 8] = this.now;
    }
    this.resetRevision++;
  }
  /** Map surviving links of the old layout to the new one by id. Others end. */
  private remap(layout: TrafficLayout) {
    const previous = this.layout;
    if (!previous) {
      this.clear();
      return;
    }
    const index = new Map<string, number>();
    for (const [i, id] of layout.connectionIds.entries()) index.set(id, i);
    const map = new Int32Array(previous.connectionIds.length).fill(-1);
    previous.connectionIds.forEach((id, i) => {
      if (!this.fadeUntil[i]) map[i] = index.get(id) ?? -1;
    });
    for (let i = 0; i < this.count; i++) {
      const slot = i * PULSE_FLOATS;
      const target = map[this.data[slot] ?? 0] ?? -1;
      if (target < 0) {
        if ((this.data[slot + 8] ?? 0) > this.now) this.data[slot + 8] = this.now;
        this.data[slot] = 0;
      } else this.data[slot] = target;
    }
    const streamData = this.streamData.slice(0, previous.connectionIds.length * 4);
    const sparse = this.sparse.slice(0, previous.connectionIds.length);
    this.streamData.fill(0);
    this.sparse.fill(0);
    this.fadeUntil.fill(0);
    this.readyAt.fill(0);
    for (let i = 0; i < map.length; i++) {
      const target = map[i] ?? -1;
      if (target < 0) continue;
      this.streamData.set(streamData.subarray(i * 4, i * 4 + 4), target * 4);
      this.sparse[target] = sparse[i] ?? 0;
    }
    this.spawnCounts.fill(0);
    this.spawnWindow = 0;
    this.returns.clear();
    this.retries.clear();
    this.rates.clear();
    this.readRates.clear();
    this.streams.clear();
    this.lastSequence = -1;
    this.lastSimulation = 0;
    // Retained marks are sent again and their visibility lists rebuilt.
    this.resetRevision++;
    this.streamRevision++;
    this.revision++;
  }
  /** `ready` gives, per link of a new layout, the display time its first mark may start. */
  ingest(frame: TrafficFrame, layout: TrafficLayout, wall: number, ready?: readonly number[]) {
    if (frame.version !== 1 && frame.version !== 2)
      throw new TypeError("Unsupported traffic frame version.");
    this.advance(wall);
    if (this.layout?.epoch !== layout.epoch) {
      this.remap(layout);
      ready?.forEach((at, link) => {
        this.readyAt[link] = at;
      });
    }
    this.layout = layout;
    if (frame.sequence <= this.lastSequence) return;
    this.lastSequence = frame.sequence;
    const span = frame.time - this.lastSimulation;
    this.lastSimulation = frame.time;
    for (let link = 0; link < layout.connectionIds.length; link++) {
      const at = link * 4;
      if (!this.fadeUntil[link]) this.streamData[at + 1] = 0;
      if (frame.links && link < frame.links.count) {
        this.streamData[at + 2] = frame.links.bytes.getUint8(link * 8) / 255;
        this.streamData[at + 3] = pulseTravelMs(
          decodeLatencyNs(frame.links.bytes.getUint16(link * 8 + 2, true), frame.version) / 1e6,
          this.span,
        );
      }
    }
    // Expired cohort entries cannot grow beyond the bounded live ring.
    for (const [key, end] of this.returns) if (end < this.now) this.returns.delete(key);
    for (const [key, end] of this.retries) if (end < this.now) this.retries.delete(key);
    let group = 0;
    const bytes = frame.pulses.bytes;
    for (let i = 0; i < frame.pulses.count; i++) {
      while (
        group + 1 < frame.groups.count &&
        i >=
          frame.groups.bytes.getUint32(group * 12 + 4, true) +
            frame.groups.bytes.getUint32(group * 12 + 8, true)
      )
        group++;
      const at = i * 16,
        link = bytes.getUint16(at, true);
      if (span > 0) this.spawnCounts[link] = (this.spawnCounts[link] ?? 0) + 1;
      const kind = bytes.getUint8(at + 2),
        outcome = bytes.getUint8(at + 3);
      const dir = bytes.getUint8(at + 14),
        flags = bytes.getUint8(at + 15);
      const duration = pulseTravelMs(1000 / bytes.getFloat32(at + 8, true), this.span);
      const t0 = frame.timeOrigin + bytes.getFloat32(at + 4, true);
      let start = Math.max(
        this.now - duration * 0.9,
        this.now + ((t0 - frame.time) * 1000) / this.speed,
      );
      // A new link fills in only after its energize head has crossed it.
      const ready = this.readyAt[link] ?? 0;
      if (ready > 0) start = Math.max(start, ready);
      const cohort = group * 65536 + link;
      if (dir === 1) start = Math.max(start, this.returns.get(cohort) ?? start);
      if (flags & 4) start = Math.max(start, this.retries.get(cohort) ?? start);
      const turn = flags & 1 ? bytes.getUint8(at + 12) / 255 : 1;
      // Errors and drops fall off the link for 240 ms after their last point.
      const end =
        start +
        duration * turn * (outcome === 1 ? 2 : 1) +
        (outcome === 2 || outcome === 3 ? 240 : 0);
      if (dir === 0 && outcome !== 1 && this.returns.size < PULSE_CAPACITY)
        this.returns.set(cohort, start + duration * turn);
      if (outcome === 1 && this.retries.size < PULSE_CAPACITY) this.retries.set(cohort, end);
      const slot = this.head * PULSE_FLOATS;
      if (this.count === PULSE_CAPACITY && (this.data[slot + 8] ?? 0) > this.now) this.dropped++;
      this.data[slot] = link;
      this.data[slot + 1] = start;
      this.data[slot + 2] = duration;
      this.data[slot + 3] = bytes.getUint8(at + 13) / 16;
      this.data[slot + 4] = kind;
      this.data[slot + 5] = outcome;
      this.data[slot + 6] = dir;
      this.data[slot + 7] = turn;
      this.data[slot + 8] = end;
      this.data[slot + 9] = flags;
      // One mark in four stays visible over a busy stream, so direction stays readable.
      // Errors and drops always stay visible.
      const count = (this.sparse[link] ?? 0) + 1;
      this.sparse[link] = count;
      this.data[slot + 10] = count % 4 === 1 || outcome === 2 || outcome === 3 ? 1 : 0;
      this.data[slot + 11] = 0;
      this.head = (this.head + 1) % PULSE_CAPACITY;
      this.writes++;
      this.count = Math.min(PULSE_CAPACITY, this.count + 1);
      this.latestEnd = Math.max(this.latestEnd, end);
    }
    if (span > 0) this.spawnWindow += span / this.speed;
    if (this.spawnWindow >= 1) {
      for (let link = 0; link < layout.connectionIds.length; link++) {
        this.streamData[link * 4] = (this.spawnCounts[link] ?? 0) / this.spawnWindow;
        this.spawnCounts[link] = 0;
      }
      this.spawnWindow = 0;
    }
    // Density is the latest measured window, not a counter to accumulate on pause.
    // Keep existing map entries so a steady layout does not allocate per frame.
    for (const link of this.rates.keys()) this.rates.set(link, 0);
    for (const link of this.readRates.keys()) this.readRates.set(link, 0);
    for (let i = 0; i < frame.densities.count; i++) {
      const at = i * 16;
      const link = frame.densities.bytes.getUint16(at, true);
      const rate = frame.densities.bytes.getFloat32(at + 8, true);
      if (link >= layout.connectionIds.length || this.fadeUntil[link]) continue;
      this.rates.set(link, (this.rates.get(link) ?? 0) + Math.max(0, rate));
      // Kind 0 is a read.
      if (frame.densities.bytes.getUint8(at + 2) === 0)
        this.readRates.set(link, (this.readRates.get(link) ?? 0) + Math.max(0, rate));
    }
    for (const [link, rate] of this.rates)
      if (!this.fadeUntil[link]) this.streamData[link * 4 + 1] = streamLoad(rate);
    this.streamRevision++;
    this.revision++;
  }
  /** End every fade that is complete. Returns true when trace paths must be rebuilt. */
  settleFades() {
    let changed = false;
    for (let link = 0; link < (this.layout?.connectionIds.length ?? 0); link++) {
      const until = this.fadeUntil[link] ?? 0;
      if (until && until <= this.now) {
        this.end(link);
        changed = true;
      }
    }
    if (changed) this.streamRevision++;
    return changed;
  }
  /** Marks or busy streams move only while the run is playing and visible. */
  get moving() {
    if (!this.running || !this.visible) return false;
    if (this.now < this.latestEnd) return true;
    for (const rate of this.rates.values()) if (rate > 0) return true;
    return false;
  }
  /**
   * Reduced motion: a static arrow every 64 CSS px on each active trace, updated once per
   * second. The link label shows the measured rate in every motion setting.
   */
  reducedPrimitives(colors: BoardColors, zoom: number): Primitive[] {
    const result: Primitive[] = [];
    for (const [link, rate] of this.rates) {
      const length = (this.traces.data[link * 4 + 2] ?? 0) * zoom;
      if (!(this.traces.data[link * 4 + 3] ?? 0) || rate <= 0) continue;
      for (let distance = 32; distance < length; distance += 64) {
        const p = this.traces.at(link, distance / length),
          x = p.x,
          y = p.y;
        result.push({
          kind: "path",
          points: [
            { x: x - (p.dx * 5 + p.dy * 3) / zoom, y: y - (p.dy * 5 - p.dx * 3) / zoom },
            { x, y },
            { x: x - (p.dx * 5 - p.dy * 3) / zoom, y: y - (p.dy * 5 + p.dx * 3) / zoom },
          ],
          color: colors.signal,
          width: 1.5 / zoom,
        });
      }
    }
    return result;
  }
}
