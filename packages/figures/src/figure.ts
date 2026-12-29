import { cameraData, fitCamera, project, type Vec3 } from "./iso";
import { Scene } from "./scene";
import { type Attrs, attrs } from "./svg";

/** The kinds of figure. The live code picks its runtime by kind. */
export type FigureKind =
  | "story"
  | "one-machine"
  | "caching"
  | "many-machines"
  | "queues"
  | "failure"
  | "copies"
  | "partitions"
  | "planet"
  | "rack"
  | "ladder"
  | "chip"
  | "datacenter"
  | "failed"
  | "ring"
  | "quorum"
  | "valve"
  | "retries"
  | "bucket"
  | "dedupe"
  | "link"
  | "ttl"
  | "tail"
  | "timeout"
  | "lease"
  | "decode"
  | "outbox"
  | "lookup"
  | "disk"
  | "batch"
  | "restore"
  | "probes"
  | "bill"
  | "canary"
  | "streams"
  | "approval"
  | "envelope"
  | "reader"
  | "docs"
  | "skew"
  | "embed"
  | "stages"
  | "hitpath"
  | "spread"
  | "hops"
  | "detect"
  | "notfound"
  | "drain"
  | "ranks"
  | "duel"
  | "pool";

/** Build side of a figure: the static SVG and the readout values of its first frame. */
export interface FigureBuild {
  /** `data` is page data a figure draws from (the ladder steps, a failed run). */
  build(label: string, data?: unknown): BuiltFigure;
  /** Values for the readout template in the end state the static frame shows. */
  end(locale: string, words: Record<string, string>, data?: unknown): Record<string, string>;
}

export interface BuiltFigure {
  kind: FigureKind;
  width: number;
  height: number;
  /** The whole `<svg>` element. */
  svg: string;
}

/**
 * The view-box height that fits `extremes` at `width` with no empty band above or below.
 */
export function fitHeight(
  extremes: readonly Vec3[],
  width: number,
  options: { pad?: number; azimuth?: number; elevation?: number } = {},
): number {
  const pad = options.pad ?? 16;
  const cam = fitCamera(extremes, 1000, 1000, { ...options, pad: 0 });
  let minX = Number.POSITIVE_INFINITY;
  let maxX = Number.NEGATIVE_INFINITY;
  let minY = Number.POSITIVE_INFINITY;
  let maxY = Number.NEGATIVE_INFINITY;
  for (const point of extremes) {
    const [x, y] = project(cam, point);
    minX = Math.min(minX, x);
    maxX = Math.max(maxX, x);
    minY = Math.min(minY, y);
    maxY = Math.max(maxY, y);
  }
  return Math.ceil(((width - 2 * pad) * (maxY - minY)) / (maxX - minX) + 2 * pad);
}

/** A scene with a camera fitted to the figure's extreme points. */
export function stage(
  extremes: readonly Vec3[],
  width: number,
  height: number,
  options: { pad?: number; azimuth?: number; elevation?: number } = {},
): Scene {
  return new Scene(fitCamera(extremes, width, height, options));
}

/** Box corners, for the camera fit. */
export function corners(x0: number, y0: number, x1: number, y1: number, z0: number, z1: number) {
  const points: Vec3[] = [];
  for (const x of [x0, x1])
    for (const y of [y0, y1]) for (const z of [z0, z1]) points.push([x, y, z]);
  return points;
}

export function figureSvg(
  kind: FigureKind,
  scene: Scene,
  width: number,
  height: number,
  label: string,
  body = scene.render(),
  className = "",
  /** Data the live code reads from the drawing (`data-set`, `data-mode`). */
  extra: Attrs = {},
): BuiltFigure {
  const svg = `<svg${attrs({
    class: className ? `fx-svg ${className}` : "fx-svg",
    viewBox: `0 0 ${width} ${height}`,
    role: "img",
    "aria-label": label,
    "data-cam": cameraData(scene.cam),
    focusable: "false",
    ...extra,
  })}>${body}</svg>`;
  return { kind, width, height, svg };
}
