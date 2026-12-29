import { type BuiltFigure, corners, figureSvg, fitHeight, stage } from "../figure";
import type { Vec2, Vec3 } from "../iso";
import { disc, trace } from "../parts";
import { chamfer, onFloor } from "../solid";
import { el } from "../svg";
import { LADDER } from "./layouts";

export interface LadderStep {
  /** The step name, already translated. */
  name: string;
  /** The time as the page writes it ("100 ns", "20 to 40 ms"). */
  time: string;
  ms: number;
}

const W = 620;

/**
 * The numbers page: the latency ladder as a delay line on a ruler board. The copper line runs
 * along a log scale, one decade per segment; each step is a gold pad with a small part on a
 * stub, so a decade more is the same distance more. A mark runs the line at one decade per
 * beat and the readout names the step it passes.
 */
export function ladderFigure(label: string, steps: readonly LadderStep[]): BuiltFigure {
  const { top, depth, line } = LADDER;
  const logs = steps.map((step) => Math.log10(step.ms));
  const first = Math.floor(Math.min(...logs));
  const last = Math.ceil(Math.max(...logs));
  const length = LADDER.x(last, first) + LADDER.margin;
  const extremes: Vec3[] = corners(0, 0, length, depth, -4, top + 4);
  const view = { pad: 6, azimuth: 80, elevation: 36 };
  const H = fitHeight(extremes, W, view);
  const scene = stage(extremes, W, H, view);
  const cam = scene.cam;

  // Decade ticks: a long tick at each power of ten, short ones between; a bar at each unit.
  const ticks: Vec2[][] = [];
  const bars: Vec2[][] = [];
  // Unit zones: every other unit (µs, s) is a faint copper pour, like segments of a ruler.
  const zones: string[] = [];
  for (let start = Math.ceil(first / 3) * 3 - 3; start < last; start += 3) {
    if ((((start / 3) % 2) + 2) % 2 === 0) continue;
    const x0 = Math.max(LADDER.margin / 2, LADDER.x(Math.max(first, start), first));
    const x1 = Math.min(length - LADDER.margin / 2, LADDER.x(Math.min(last, start + 3), first));
    if (x1 > x0) zones.push(onFloor(cam, chamfer(x0, 2, x1 - x0, depth - 4), top, true));
  }
  for (let decade = first; decade <= last; decade++) {
    const x = LADDER.x(decade, first);
    ticks.push([
      [x, depth - 2],
      [x, depth - 9],
    ]);
    // ns, µs, ms, s start at 1e-6, 1e-3, 1 and 1e3 ms.
    if (decade % 3 === 0)
      bars.push([
        [x, 2],
        [x, depth - 2],
      ]);
    if (decade === last) break;
    for (let k = 2; k <= 9; k++) {
      const xs = LADDER.x(decade + Math.log10(k), first);
      ticks.push([
        [xs, depth - 2],
        [xs, depth - 5],
      ]);
    }
  }
  const pads = steps.map((step, i): Vec2 => {
    const x = LADDER.x(Math.log10(step.ms), first);
    return [x, i % 2 === 0 ? line - LADDER.row : line + LADDER.row];
  });
  scene.solid(chamfer(0, 0, length, depth, 5), -4, top + 4, {
    material: "board",
    onTop:
      el("path", { class: "tr-pour", d: zones.join("") }) +
      el("path", { class: "silk", d: ticks.map((points) => onFloor(cam, points, top)).join("") }) +
      el("path", { class: "silk", d: bars.map((points) => onFloor(cam, points, top)).join("") }) +
      el("path", {
        class: "silk",
        d: onFloor(
          cam,
          [
            [0, depth - 2],
            [length, depth - 2],
          ],
          top,
        ),
      }) +
      el("path", {
        class: "tr",
        d:
          trace(
            cam,
            [
              [LADDER.margin / 2, line],
              [length - LADDER.margin / 2, line],
            ],
            top,
          ) +
          pads
            .map(([x, y]) =>
              trace(
                cam,
                [
                  [x, line],
                  [x, y],
                ],
                top,
              ),
            )
            .join(""),
      }) +
      pads
        .map(([x, y], i) =>
          el("path", {
            class: "pd",
            "data-rung": i,
            "data-name": steps[i]?.name,
            "data-time": steps[i]?.time,
            "data-ms": steps[i]?.ms,
            d: disc(cam, x, y, 2.6, top, 12),
          }),
        )
        .join("") +
      el("g", { "data-k": "marks" }),
  });
  return figureSvg("ladder", scene, W, H, label);
}
