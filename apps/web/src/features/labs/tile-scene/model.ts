import { type Box, iou } from "../suppress-boxes/model";
// Image coordinates are in six-pixel units. Tiles include half the overlap
// on each internal edge and receive zero padding at the image boundary.
export const people = [
  { x: 117, y: 53, w: 16 },
  { x: 172, y: 90, w: 14 },
  { x: 242, y: 146, w: 12 },
  { x: 308, y: 64, w: 10 },
  { x: 54, y: 124, w: 20 },
  { x: 201, y: 42, w: 16 },
];
export const layouts = [
  [1, 1],
  [2, 1],
  [3, 2],
  [4, 2],
] as const;
export function tile(layout: number, overlap: number, merge: boolean) {
  const [cols, rows] = layouts[layout] ?? layouts[0];
  const w = 360 / cols,
    h = 180 / rows;
  const pad = cols === 1 ? 0 : overlap / 12;
  const scale = 640 / (Math.max(w, h) + 2 * pad);
  const tiles = Array.from({ length: rows * cols }, (_, i) => ({
    x: (i % cols) * w - pad,
    y: Math.floor(i / cols) * h - pad,
  }));
  // This detector requires the entire person and a minimum width of 44 input pixels.
  // Round each prediction on the tile, then map it back to the full frame.
  const predictions: Box[] = [];
  for (const t of tiles) {
    for (const p of people) {
      const pixels = p.w * scale;
      const x = p.x - t.x,
        y = p.y - t.y,
        r = p.w / 2;
      if (pixels < 44 || x < r || x > w + 2 * pad - r || y < r || y > h + 2 * pad - r) continue;
      const box = {
        x: t.x + Math.round(x * scale) / scale,
        y: t.y + Math.round(y * scale) / scale,
        w: p.w,
        h: p.w,
      };
      if (!merge || !predictions.some((a) => iou(a, box) > 0.5)) predictions.push(box);
    }
  }
  const targets = people.map((p) => ({
    ...p,
    pixels: p.w * scale,
    hits: predictions.filter((b) => iou(b, { ...p, h: p.w }) > 0.5).length,
  }));
  const found = targets.filter((t) => t.hits > 0).length;
  const duplicates = targets.reduce((sum, t) => sum + t.hits, 0) - found;
  return {
    cols,
    rows,
    w,
    h,
    pad,
    targets,
    found,
    duplicates,
    passes: tiles.length,
    minPixels: Math.min(...targets.map((t) => t.pixels)),
  };
}
