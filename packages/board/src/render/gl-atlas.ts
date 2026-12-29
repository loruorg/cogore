import { RendererCapacityError } from "./renderer-capacity";
import type { Primitive } from "./scene";

type Label = Extract<Primitive, { kind: "text" }>;
export interface AtlasEntry {
  x: number;
  y: number;
  w: number;
  h: number;
  left: number;
  top: number;
  width: number;
  height: number;
  advance: number;
}
export interface AtlasRect {
  x: number;
  y: number;
  w: number;
  h: number;
}
export const ATLAS_SIZE = 2048;
const GAP = 4;

/** Device pixels per world unit, rounded up to a half-octave step so text is never magnified. */
export function textRasterScale(zoom: number, dpr: number) {
  const scale = Math.max(0.05, zoom * dpr);
  return Math.min(8, Math.max(0.25, 2 ** (Math.ceil(Math.log2(scale) * 2 - 0.05) / 2)));
}

/**
 * Text is drawn once per font, text and raster step. A camera change inside one step never
 * writes this texture; only the rectangle of new labels is uploaded.
 */
export class LabelAtlas {
  readonly canvas =
    typeof document === "undefined"
      ? new OffscreenCanvas(ATLAS_SIZE, ATLAS_SIZE)
      : document.createElement("canvas");
  readonly entries = new Map<string, AtlasEntry>();
  readonly context: CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D;
  revision = 0;
  /** True after a reset: the whole texture must be written again. */
  full = true;
  private dirty: { x0: number; y0: number; x1: number; y1: number } | undefined;
  private x = GAP;
  private y = GAP;
  private row = 0;
  constructor() {
    this.canvas.width = this.canvas.height = ATLAS_SIZE;
    const canvas = this.canvas;
    const context =
      typeof OffscreenCanvas !== "undefined" && canvas instanceof OffscreenCanvas
        ? canvas.getContext("2d")
        : (canvas as HTMLCanvasElement).getContext("2d");
    if (!context) throw new Error("The board text canvas is not available.");
    this.context = context;
  }
  reset() {
    this.context.clearRect(0, 0, ATLAS_SIZE, ATLAS_SIZE);
    this.entries.clear();
    this.x = this.y = GAP;
    this.row = 0;
    this.full = true;
    this.dirty = undefined;
    this.revision++;
  }
  /** The changed region since the last call, in pixels. */
  take(): AtlasRect | undefined {
    const dirty = this.dirty;
    this.dirty = undefined;
    this.full = false;
    if (!dirty) return undefined;
    return { x: dirty.x0, y: dirty.y0, w: dirty.x1 - dirty.x0, h: dirty.y1 - dirty.y0 };
  }
  get(label: Label, scale = 3): AtlasEntry {
    const px = Math.max(1, Math.round(label.size * scale * 4) / 4);
    const font = `${label.weight ?? 400} ${px}px system-ui, sans-serif`;
    const key = `${font}:${label.text}`;
    const found = this.entries.get(key);
    if (found) return found;
    const ctx = this.context;
    ctx.font = font;
    const metrics = ctx.measureText(label.text);
    const left = Math.ceil(metrics.actualBoundingBoxLeft),
      top = Math.ceil(metrics.actualBoundingBoxAscent);
    const width =
      Math.ceil(Math.max(metrics.width, metrics.actualBoundingBoxRight) + left) + GAP * 2;
    const height =
      Math.ceil(metrics.actualBoundingBoxAscent + metrics.actualBoundingBoxDescent) + GAP * 2;
    if (width > ATLAS_SIZE - GAP * 2 || height > ATLAS_SIZE - GAP * 2)
      throw new RendererCapacityError("The board label is too large.");
    if (this.x + width > ATLAS_SIZE - GAP) {
      this.x = GAP;
      this.y += this.row;
      this.row = 0;
    }
    if (this.y + height > ATLAS_SIZE - GAP)
      throw new RendererCapacityError("The board text atlas is full.");
    ctx.fillStyle = "#fff";
    ctx.textBaseline = "alphabetic";
    ctx.fillText(label.text, this.x + GAP + left, this.y + GAP + top);
    const ratio = px / label.size;
    const entry = {
      x: this.x / ATLAS_SIZE,
      y: this.y / ATLAS_SIZE,
      w: width / ATLAS_SIZE,
      h: height / ATLAS_SIZE,
      left: (left + GAP) / ratio,
      top: (top + GAP) / ratio,
      width: width / ratio,
      height: height / ratio,
      advance: metrics.width / ratio,
    };
    this.entries.set(key, entry);
    const dirty = this.dirty ?? { x0: this.x, y0: this.y, x1: this.x, y1: this.y };
    dirty.x0 = Math.min(dirty.x0, this.x);
    dirty.y0 = Math.min(dirty.y0, this.y);
    dirty.x1 = Math.max(dirty.x1, this.x + width);
    dirty.y1 = Math.max(dirty.y1, this.y + height);
    this.dirty = dirty;
    this.x += width;
    this.row = Math.max(this.row, height);
    this.revision++;
    return entry;
  }
}
