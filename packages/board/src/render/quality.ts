export interface RenderQuality {
  readonly density: number;
  readonly shimmer: boolean;
  readonly dpr: number;
  readonly streamThreshold: number;
}

/** Missed frames must add up to this much display time before quality steps down. */
export const OVERLOAD_MS = 2000;
/** Cheap frames must add up to this much time before quality steps up again. */
export const RECOVER_MS = 5000;

/**
 * Measures draw cost, not frame interval. A frame is missed when its CPU draw time (main
 * thread plus the worker draw) does not fit in the measured refresh interval. A healthy
 * 60 Hz or 120 Hz display never loses quality, and idle gaps never count.
 */
export class QualityGovernor implements RenderQuality {
  level = 0;
  /** Measured refresh interval in ms. */
  refresh = 1000 / 60;
  /** Smoothed draw cost in ms, for diagnostics. */
  cost = 0;
  private last: number | undefined;
  private readonly intervals = new Float64Array(24);
  private sample = 0;
  private missed = 0;
  private healthy = 0;
  private cheap = 0;
  get density() {
    return this.level >= 1 ? 0.5 : 1;
  }
  get shimmer() {
    return this.level < 2;
  }
  get dpr() {
    return this.level >= 4 ? 1 : this.level >= 3 ? 1.5 : 2;
  }
  get streamThreshold() {
    return this.level >= 5 ? 0.5 : 1;
  }
  /** Forget timing across a pause, a hidden page or a settings change. */
  idle() {
    this.last = undefined;
    this.missed = this.healthy = this.cheap = 0;
  }
  /** The budget leaves room for compositing and input in each refresh interval. */
  get budget() {
    return this.refresh * 0.8;
  }
  private observe(interval: number) {
    this.intervals[this.sample++ % this.intervals.length] = interval;
    let shortest = Infinity;
    for (const value of this.intervals) if (value >= 4) shortest = Math.min(shortest, value);
    // Display refresh is the shortest recent interval. Missed frames only make intervals longer.
    if (shortest < Infinity && this.sample >= 4) this.refresh = Math.max(4, Math.min(50, shortest));
  }
  /**
   * Record one presented frame. `wall` is the frame time; `cost` is draw time in ms.
   * Returns true when the level changed.
   */
  frame(wall: number, cost: number): boolean {
    const previous = this.last;
    this.last = wall;
    this.cost = this.cost ? this.cost + (cost - this.cost) * 0.1 : cost;
    if (previous === undefined) return false;
    const elapsed = wall - previous;
    // A long gap is idle time or a hidden page, not a slow frame.
    if (elapsed <= 0 || elapsed > 250) {
      this.missed = this.healthy = this.cheap = 0;
      return false;
    }
    this.observe(elapsed);
    const budget = this.budget;
    if (cost > budget) {
      this.missed += Math.max(elapsed, this.refresh);
      this.healthy = this.cheap = 0;
    } else {
      this.healthy += elapsed;
      // One second of good frames clears an earlier burst.
      if (this.healthy >= 1000) this.missed = 0;
      if (cost < budget * 0.4) this.cheap += elapsed;
      else this.cheap = 0;
    }
    if (this.missed >= OVERLOAD_MS && this.level < 5) {
      this.level++;
      this.missed = 0;
      return true;
    }
    if (this.cheap >= RECOVER_MS && this.level > 0) {
      this.level--;
      this.cheap = 0;
      return true;
    }
    return false;
  }
}
