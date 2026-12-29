import type { Camera } from "../model/board";
import { PULSE_CAPACITY, PULSE_FLOATS, type Traffic } from "./traffic";

/**
 * Fixed slot lists and a bit set cull whole traces before software or hardware GL work.
 * A link is hidden (0), shows every mark (1), or shows only its sparse marks over a stream (2).
 */
export class PulseVisibility {
  readonly data = new Float32Array(PULSE_CAPACITY * PULSE_FLOATS);
  private readonly heads = new Int32Array(65_536).fill(-1);
  private readonly links = new Int32Array(PULSE_CAPACITY).fill(-1);
  private readonly next = new Int32Array(PULSE_CAPACITY).fill(-1);
  private readonly previous = new Int32Array(PULSE_CAPACITY).fill(-1);
  private readonly visible = new Uint8Array(65_536);
  private readonly selected = new Uint32Array(PULSE_CAPACITY / 32);
  private writes = 0;
  private reset = -1;
  private sampled = false;
  private traceCount = 0;
  count = 0;
  revision = 0;

  private source: Float32Array | undefined;
  private select(slot: number, link: number) {
    const word = slot >>> 5,
      bit = 1 << (slot & 31);
    const mode = link >= 0 ? (this.visible[link] ?? 0) : 0;
    const shown =
      mode === 1
        ? !this.sampled || !(slot & 2)
        : mode === 2 && (this.source?.[slot * PULSE_FLOATS + 10] ?? 0) > 0.5;
    if (shown) this.selected[word] = (this.selected[word] ?? 0) | bit;
    else this.selected[word] = (this.selected[word] ?? 0) & ~bit;
  }

  private put(slot: number, link: number) {
    const old = this.links[slot] ?? -1;
    if (old !== link) {
      const previous = this.previous[slot] ?? -1,
        next = this.next[slot] ?? -1;
      if (previous >= 0) this.next[previous] = next;
      else if (old >= 0) this.heads[old] = next;
      if (next >= 0) this.previous[next] = previous;
      const first = this.heads[link] ?? -1;
      this.previous[slot] = -1;
      this.next[slot] = first;
      if (first >= 0) this.previous[first] = slot;
      this.heads[link] = slot;
      this.links[slot] = link;
    }
    this.select(slot, link);
  }

  update(traffic: Traffic, camera: Camera, width: number, height: number, density = 1) {
    let dirty = false;
    this.source = traffic.data;
    if (this.reset !== traffic.resetRevision) {
      this.heads.fill(-1);
      this.links.fill(-1);
      this.next.fill(-1);
      this.previous.fill(-1);
      this.selected.fill(0);
      this.writes = 0;
      this.reset = traffic.resetRevision;
      dirty = true;
    }
    const sampled = density < 1,
      samplingChanged = sampled !== this.sampled;
    this.sampled = sampled;
    // The largest protocol mark is 8 * (255 / 16) CSS px, plus its lane.
    const margin = 132;
    for (let link = 0; link < Math.max(this.traceCount, traffic.traces.count); link++) {
      const at = link * 4,
        bounds = traffic.traces.bounds;
      const enabled =
        link < traffic.traces.count &&
        traffic.traces.data[at + 3] &&
        (bounds[at + 2] ?? 0) * camera.zoom + camera.x >= -margin &&
        (bounds[at + 3] ?? 0) * camera.zoom + camera.y >= -margin &&
        (bounds[at] ?? 0) * camera.zoom + camera.x <= width + margin &&
        (bounds[at + 1] ?? 0) * camera.zoom + camera.y <= height + margin;
      const value = enabled ? (traffic.streams.pulseEnabled[link] ? 1 : 2) : 0;
      if (this.visible[link] !== value || samplingChanged) {
        this.visible[link] = value;
        for (let slot = this.heads[link] ?? -1; slot >= 0; slot = this.next[slot] ?? -1)
          this.select(slot, link);
        dirty = true;
      }
    }
    this.traceCount = traffic.traces.count;
    const changed = Math.min(PULSE_CAPACITY, traffic.writes - this.writes);
    if (changed > 0) {
      const first = (traffic.head - changed + PULSE_CAPACITY) % PULSE_CAPACITY;
      for (let i = 0; i < changed; i++) {
        const slot = (first + i) % PULSE_CAPACITY;
        this.put(slot, traffic.data[slot * PULSE_FLOATS] ?? 0);
      }
      this.writes = traffic.writes;
      dirty = true;
    }
    if (!dirty) return;
    let count = 0;
    // Ascending slot order preserves the original overlap order without sorting.
    for (let word = 0; word < this.selected.length; word++) {
      let bits = this.selected[word] ?? 0;
      while (bits) {
        const bit = 31 - Math.clz32(bits & -bits);
        const source = (word * 32 + bit) * PULSE_FLOATS,
          target = count++ * PULSE_FLOATS;
        for (let field = 0; field < PULSE_FLOATS; field++)
          this.data[target + field] = traffic.data[source + field] ?? 0;
        bits = (bits & (bits - 1)) >>> 0;
      }
    }
    this.count = count;
    this.revision++;
  }
}
