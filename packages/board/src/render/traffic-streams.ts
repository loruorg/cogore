import type { Traffic } from "./traffic";

export const STREAM_FADE_MS = 120;
/**
 * The simulator samples at most 24 marks per link each second. Above about twice that real
 * rate, discrete marks understate the load, so the link also shows a stream at every zoom.
 */
export const BUSY_LOAD = Math.log10(1 + 48) / 4;
/**
 * Separate display state. No value from here goes back to the simulator.
 * A busy link shows a moving dash stream; one mark in four stays above it for direction.
 */
export class TrafficStreams {
  // Per link: fade start value, target value, start time, semantic level (-1: removed link).
  readonly data = new Float32Array(65_536 * 4);
  readonly pulseEnabled = new Uint8Array(65_536).fill(1);
  private readonly levels = new Int8Array(65_536).fill(-1);
  revision = 0;
  count = 0;
  clear() {
    this.data.fill(0);
    this.pulseEnabled.fill(1);
    this.levels.fill(-1);
    this.count = 0;
    this.revision++;
  }
  blend(link: number, now: number) {
    const at = link * 4,
      from = this.data[at] ?? 0,
      target = this.data[at + 1] ?? 0;
    return (
      from +
      (target - from) * Math.max(0, Math.min(1, (now - (this.data[at + 2] ?? 0)) / STREAM_FADE_MS))
    );
  }
  update(traffic: Traffic, zoom: number, threshold = 1) {
    this.count = 0;
    let changed = false;
    for (let link = 0; link < traffic.traces.count; link++) {
      const size = (traffic.traces.sizes[link] ?? 88) * zoom;
      let level = this.levels[link] ?? -1;
      if (level < 0) level = size < 20 ? 0 : size < 48 ? 1 : 2;
      else {
        if (level === 0 && size > 22) level = 1;
        if (level === 1 && size > 52.8) level = 2;
        if (level === 2 && size < 43.2) level = 1;
        if (level === 1 && size < 18) level = 0;
      }
      const at = link * 4;
      const load = traffic.streamData[at + 1] ?? 0,
        removed = load < 0;
      const target =
        removed ||
        level === 0 ||
        (traffic.streamData[at] ?? 0) > (level === 1 ? 8 : 24) * threshold ||
        load >= BUSY_LOAD
          ? 1
          : 0;
      if (this.data[at + 1] !== target) {
        this.data[at] = traffic.running ? this.blend(link, traffic.now) : target;
        this.data[at + 1] = target;
        this.data[at + 2] = traffic.now;
        changed = true;
      }
      this.levels[link] = level;
      const shown = removed ? -1 : level;
      if (this.data[at + 3] !== shown) {
        this.data[at + 3] = shown;
        changed = true;
      }
      const blend = this.blend(link, traffic.now);
      // Removed links fade every mark. Busy links keep the sparse marks.
      this.pulseEnabled[link] = removed || blend < 1 ? 1 : 0;
      if ((target || blend > 0) && !removed) this.count++;
    }
    if (changed) this.revision++;
  }
}
