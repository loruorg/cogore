import type { Camera } from "../model/board";
import type { NodeStateView } from "./node-state";
import type { RenderQuality } from "./quality";
import type { BoardColors, Primitive } from "./scene";
import { retainSceneGroups, sceneGeneration, sceneGroups } from "./scene-cache";
import { PULSE_CAPACITY, PULSE_FLOATS, TRACE_TEXTURE_WIDTH, Traffic } from "./traffic";

export interface ScenePatch {
  length: number;
  changes: { at: number; primitives: Primitive[] }[];
}

/** Only current groups are retained. A camera-only frame has no scene payload. */
export class SceneSender {
  private source: Primitive[] | undefined;
  private generation = -1;
  private readonly groups: Primitive[][] = [];
  encode(primitives: Primitive[]): ScenePatch | undefined {
    const generation = sceneGeneration(primitives);
    if (this.source === primitives && this.generation === generation) return;
    const groups = sceneGroups(primitives) ?? [];
    const changes: ScenePatch["changes"] = [];
    let used = 0;
    for (let at = 0; at < groups.length; at++) {
      const group = groups[at];
      if (!group) continue;
      used += group.length;
      if (this.groups[at] !== group) {
        changes.push({ at, primitives: group });
        this.groups[at] = group;
      }
    }
    let length = groups.length;
    // Placement and reduced-motion arrows can follow the cached groups.
    if (used < primitives.length) {
      const tail = primitives.slice(used);
      const prior = this.groups[length];
      if (!prior || prior.length !== tail.length || tail.some((item, i) => item !== prior[i])) {
        changes.push({ at: length, primitives: tail });
        this.groups[length] = tail;
      }
      length++;
    }
    this.groups.length = length;
    this.source = primitives;
    this.generation = generation;
    return { length, changes };
  }
}

export class SceneReceiver {
  readonly primitives: Primitive[] = [];
  private readonly groups: Primitive[][] = [];
  apply(patch: ScenePatch) {
    for (const change of patch.changes) this.groups[change.at] = change.primitives;
    this.groups.length = patch.length;
    this.primitives.length = 0;
    for (const group of this.groups) for (const item of group) this.primitives.push(item);
    retainSceneGroups(this.primitives, this.groups);
  }
}

type Target = "data" | "traces" | "bounds" | "sizes" | "streamData";
interface Chunk {
  target: Target;
  start: number;
  offset: number;
  length: number;
}
export interface TrafficPacket {
  buffer: ArrayBuffer;
  floats: number;
  chunks: Chunk[];
  reset: boolean;
  state: Pick<Traffic, "now" | "running" | "count" | "head" | "writes" | "revision" | "occluder">;
  streamRevision: number;
  traces: {
    count: number;
    revision: number;
    topologyRevision: number;
    sizeRevision: number;
    dataLength: number;
    boundsLength: number;
  };
}

const ROW = TRACE_TEXTURE_WIDTH * 4;

/** Reuse one returned transfer buffer. Send new ring slots and changed trace rows only. */
export class TrafficSender {
  private source: Traffic | undefined;
  private reset = -1;
  private writes = 0;
  private traces = -1;
  private topology = -1;
  private sizes = -1;
  private stream = -1;
  encode(traffic: Traffic, reusable: ArrayBuffer): TrafficPacket {
    const reset = this.source !== traffic || this.reset !== traffic.resetRevision;
    const chunks: Chunk[] = [];
    let floats = 0;
    const sources: Float32Array[] = [];
    const add = (target: Target, source: Float32Array, start: number, length: number) => {
      if (!length) return;
      chunks.push({ target, start, length, offset: floats });
      sources.push(source);
      floats += length;
    };
    const changed = reset ? traffic.count : Math.min(PULSE_CAPACITY, traffic.writes - this.writes);
    if (changed > 0) {
      const first = (traffic.head - changed + PULSE_CAPACITY) % PULSE_CAPACITY;
      const end = Math.min(first + changed, PULSE_CAPACITY);
      add("data", traffic.data, first * PULSE_FLOATS, (end - first) * PULSE_FLOATS);
      add("data", traffic.data, 0, (changed - (end - first)) * PULSE_FLOATS);
    }
    const paths = traffic.traces;
    const topology = reset || paths.topologyRevision !== this.topology;
    const rows = (target: "traces" | "bounds", data: Float32Array, versions: Float64Array) => {
      if (topology) add(target, data, 0, data.length);
      else if (paths.revision !== this.traces) {
        for (let row = 0; row < versions.length; row++) {
          if ((versions[row] ?? 0) <= this.traces) continue;
          const start = row;
          while (row + 1 < versions.length && (versions[row + 1] ?? 0) > this.traces) row++;
          add(target, data, start * ROW, (row - start + 1) * ROW);
        }
      }
    };
    rows("traces", paths.data, paths.dataRows);
    rows("bounds", paths.bounds, paths.boundsRows);
    if (reset || paths.sizeRevision !== this.sizes)
      add("sizes", paths.sizes, 0, paths.sizes.length);
    if (reset || this.stream !== traffic.streamRevision || topology)
      add("streamData", traffic.streamData, 0, Math.max(1, Math.ceil(paths.count / 1024)) * ROW);
    let capacity = Math.max(4096, reusable.byteLength);
    while (capacity < floats * 4) capacity *= 2;
    const buffer = capacity === reusable.byteLength ? reusable : new ArrayBuffer(capacity);
    const output = new Float32Array(buffer);
    for (let i = 0; i < chunks.length; i++) {
      const chunk = chunks[i],
        source = sources[i];
      if (!chunk || !source) continue;
      output.set(source.subarray(chunk.start, chunk.start + chunk.length), chunk.offset);
    }
    this.source = traffic;
    this.reset = traffic.resetRevision;
    this.writes = traffic.writes;
    this.traces = paths.revision;
    this.topology = paths.topologyRevision;
    this.sizes = paths.sizeRevision;
    this.stream = traffic.streamRevision;
    return {
      buffer,
      floats,
      chunks,
      reset,
      state: {
        now: traffic.now,
        running: traffic.running,
        count: traffic.count,
        head: traffic.head,
        writes: traffic.writes,
        revision: traffic.revision,
        occluder: [...traffic.occluder],
      },
      streamRevision: traffic.streamRevision,
      traces: {
        count: paths.count,
        revision: paths.revision,
        topologyRevision: paths.topologyRevision,
        sizeRevision: paths.sizeRevision,
        dataLength: paths.data.length,
        boundsLength: paths.bounds.length,
      },
    };
  }
}

export class TrafficReceiver {
  readonly traffic = new Traffic();
  private topology = -1;
  apply(packet: TrafficPacket) {
    const traffic = this.traffic,
      paths = traffic.traces;
    if (packet.reset) traffic.clear();
    const traceChange = packet.chunks.some(
      (chunk) => chunk.target === "traces" || chunk.target === "bounds",
    );
    if (traceChange) paths.revision++;
    if (packet.reset || this.topology !== packet.traces.topologyRevision) paths.topologyRevision++;
    this.topology = packet.traces.topologyRevision;
    if (paths.data.length !== packet.traces.dataLength) {
      paths.data = new Float32Array(packet.traces.dataLength);
      paths.dataRows = new Float64Array(packet.traces.dataLength / ROW);
    }
    if (paths.bounds.length !== packet.traces.boundsLength) {
      paths.bounds = new Float32Array(packet.traces.boundsLength);
      paths.boundsRows = new Float64Array(packet.traces.boundsLength / ROW);
    }
    if (paths.sizes.length !== packet.traces.count)
      paths.sizes = new Float32Array(packet.traces.count);
    const source = new Float32Array(packet.buffer, 0, packet.floats);
    for (const chunk of packet.chunks) {
      const target =
        chunk.target === "traces"
          ? paths.data
          : chunk.target === "bounds"
            ? paths.bounds
            : chunk.target === "sizes"
              ? paths.sizes
              : traffic[chunk.target];
      target.set(source.subarray(chunk.offset, chunk.offset + chunk.length), chunk.start);
      if (chunk.target === "traces" || chunk.target === "bounds") {
        const versions = chunk.target === "traces" ? paths.dataRows : paths.boundsRows;
        versions.fill(paths.revision, chunk.start / ROW, (chunk.start + chunk.length) / ROW);
      }
    }
    Object.assign(traffic, packet.state);
    if (packet.chunks.some((chunk) => chunk.target === "streamData")) traffic.streamRevision++;
    paths.count = packet.traces.count;
    paths.sizeRevision = packet.traces.sizeRevision;
  }
}

export interface RenderFrame {
  type: "frame";
  id: number;
  width: number;
  height: number;
  dpr: number;
  camera: Camera;
  background: string;
  sceneTime: number;
  scene?: ScenePatch;
  traffic?: TrafficPacket;
  colors?: BoardColors;
  quality?: RenderQuality;
  /** Per-object state values. Sent only when they changed. */
  states?: NodeStateView;
}
export type RendererRequest =
  | { type: "init"; canvas: OffscreenCanvas; measure: boolean }
  | RenderFrame;
export type RendererReply =
  | { type: "ready" }
  | {
      type: "frame";
      id: number;
      buffer?: ArrayBuffer;
      pendingResize: boolean;
      streamCount: number;
      /** CPU time of the worker draw in ms. The governor compares it with the refresh interval. */
      drawMs?: number;
    }
  | { type: "error"; message: string; buffer?: ArrayBuffer };
