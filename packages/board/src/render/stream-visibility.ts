import type { Camera } from "../model/board";
import type { Traffic } from "./traffic";

/** Retain addresses for visible stream segments. Route positions stay in the trace texture. */
export class StreamVisibility {
  data = new Float32Array(0);
  count = 0;
  revision = 0;
  private traces: Traffic["traces"] | undefined;
  private topology = -1;

  update(traffic: Traffic, camera: Camera, width: number, height: number) {
    const { data: traces, bounds, count: links } = traffic.traces;
    let count = 0,
      changed = false;
    if (this.traces !== traffic.traces || this.topology !== traffic.traces.topologyRevision) {
      let required = 0;
      for (let link = 0; link < links; link++)
        required += Math.max(0, (traces[link * 4 + 1] ?? 0) - 1) * 2;
      if (required > this.data.length) {
        let capacity = Math.max(1024, this.data.length);
        while (capacity < required) capacity *= 2;
        const next = new Float32Array(capacity);
        next.set(this.data);
        this.data = next;
        changed = true;
      }
      this.traces = traffic.traces;
      this.topology = traffic.traces.topologyRevision;
    }
    for (let link = 0; link < links; link++) {
      const at = link * 4;
      if (
        (traces[at + 3] ?? 0) < 0.5 ||
        (traffic.streamData[at + 1] ?? 0) <= 0 ||
        traffic.streams.blend(link, traffic.now) <= 0
      )
        continue;
      // Stream particles reach 12 CSS px past the trace: lane, size and trail.
      if (
        (bounds[at + 2] ?? 0) * camera.zoom + camera.x + 12 < 0 ||
        (bounds[at + 3] ?? 0) * camera.zoom + camera.y + 12 < 0 ||
        (bounds[at] ?? 0) * camera.zoom + camera.x - 12 > width ||
        (bounds[at + 1] ?? 0) * camera.zoom + camera.y - 12 > height
      )
        continue;
      const points = traces[at + 1] ?? 0;
      for (let point = 1; point < points; point++) {
        const address = count++ * 2;
        if (this.data[address] !== link || this.data[address + 1] !== point) {
          this.data[address] = link;
          this.data[address + 1] = point;
          changed = true;
        }
      }
    }
    if (changed || this.count !== count) this.revision++;
    this.count = count;
  }
}
