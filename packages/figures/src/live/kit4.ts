import { pointsOf } from "../svg";
import { attr, clamp, control, type Host, slider } from "./core";

/**
 * A track in view-box points, read back from a drawn path: marks run along the copper the
 * build drew, so the live code needs no layout data.
 */
export class PathTrack {
  readonly points: [number, number][];
  readonly lengths: number[] = [0];
  readonly angles: number[] = [];
  readonly length: number;
  constructor(points: readonly (readonly [number, number])[]) {
    this.points = points.map(([x, y]) => [x, y]);
    let sum = 0;
    for (let i = 1; i < this.points.length; i++) {
      const a = this.points[i - 1] as [number, number];
      const b = this.points[i] as [number, number];
      sum += Math.hypot(b[0] - a[0], b[1] - a[1]);
      this.lengths.push(sum);
      this.angles.push((Math.atan2(b[1] - a[1], b[0] - a[0]) * 180) / Math.PI);
    }
    this.length = sum;
  }
  static of(path: Element | null | undefined): PathTrack | null {
    const d = path?.getAttribute("d");
    if (!d) return null;
    const points = pointsOf(d);
    return points.length > 1 ? new PathTrack(points) : null;
  }
  /** View-box point and angle at fraction s (0 to 1) of the length. */
  at(s: number): [number, number, number] {
    const d = clamp(s) * this.length;
    let i = 1;
    while (i < this.lengths.length - 1 && (this.lengths[i] as number) < d) i++;
    const a = this.points[i - 1] as [number, number];
    const b = this.points[i] as [number, number];
    const from = this.lengths[i - 1] as number;
    const span = (this.lengths[i] as number) - from || 1;
    const t = (d - from) / span;
    return [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, this.angles[i - 1] ?? 0];
  }
}

/**
 * Steps of a figure with modes: the stage becomes a switch (two modes) or a group of choices
 * (more), and Space, Enter, a tap or the arrow keys change the mode.
 */
export function modeKeys(key: string, mode: number, count: number): number | null {
  if (key === " " || key === "Enter") return (mode + 1) % count;
  if (key === "ArrowRight" || key === "ArrowUp") return Math.min(count - 1, mode + 1);
  if (key === "ArrowLeft" || key === "ArrowDown") return Math.max(0, mode - 1);
  if (key === "Home") return 0;
  if (key === "End") return count - 1;
  return null;
}

/**
 * The stage as the mode control of a set: a switch for two modes (tap, Space, Enter, arrows),
 * a slider for more (arrows, Home, End, a drag, a tap steps on and wraps). Returns `release`.
 */
export function modeControl(
  host: Host,
  count: number,
  start: number,
  change: (mode: number) => void,
  word: (mode: number) => string,
): { release(): void; set(mode: number): void } {
  if (count > 2) {
    const handle = slider(host, {
      label: host.stage.dataset.label ?? "",
      min: 0,
      max: count - 1,
      step: 1,
      value: start,
      text: word,
      change,
    });
    return { release: () => handle.release(), set: (mode) => handle.set(mode) };
  }
  let mode = start;
  const apply = (next: number) => {
    mode = next;
    attr(host.stage, "aria-checked", String(mode === count - 1));
    change(mode);
  };
  attr(host.stage, "aria-checked", String(mode === count - 1));
  const release = control(
    host,
    "switch",
    host.stage.dataset.label ?? "",
    (event) => {
      const next = modeKeys(event.key, mode, count);
      if (next === null) return false;
      apply(next);
      return true;
    },
    () => apply((mode + 1) % count),
  );
  return {
    release: () => {
      release();
      host.stage.removeAttribute("aria-checked");
    },
    set: (next) => {
      if (next !== mode) apply(next);
    },
  };
}
