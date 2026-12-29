import { type Box, iou } from "../suppress-boxes/model";
export const last = 24;
type Detection = Box & { person: number; score: number };
export function detections(frame: number): Detection[] {
  const distance = 10 * (frame - 12);
  const score = distance === 0 ? 0 : Math.abs(distance) <= 20 ? 0.35 : 0.92;
  return [
    { x: 180 + distance, y: 86, person: 1, score, w: 44, h: 44 },
    { x: 180 - distance, y: 112, person: 2, score, w: 44, h: 44 },
  ];
}
type Track = { id: number; last: Detection; seen: number; vx: number; trail: Detection[] };
export function follow(end: number, weak: boolean, motion: boolean) {
  const tracks: Track[] = detections(0).map((d, i) => ({
    id: i + 1,
    last: d,
    seen: 0,
    vx: 0,
    trail: [d],
  }));
  let switches = 0;
  for (let frame = 1; frame <= end; frame++) {
    const boxes = detections(frame);
    const free = new Set(tracks);
    const used = new Set<Detection>();
    // First associate strong detections. The second pass may only extend an existing track.
    for (const threshold of weak ? [0.6, 0.2] : [0.6]) {
      const edges = tracks
        .flatMap((track) => {
          const dt = frame - track.seen;
          const predicted = { ...track.last, x: track.last.x + (motion ? track.vx * dt : 0) };
          return boxes
            .filter((b) => b.score >= threshold)
            .map((box) => ({ track, box, dt, quality: iou(predicted, box) }));
        })
        .sort((a, b) => b.quality - a.quality);
      for (const { track, box, dt, quality } of edges) {
        if (quality < 0.15 || !free.has(track) || used.has(box)) continue;
        if (track.last.person !== box.person) switches++;
        track.vx = (box.x - track.last.x) / dt;
        track.last = box;
        track.seen = frame;
        track.trail.push(box);
        free.delete(track);
        used.add(box);
      }
    }
  }
  return { tracks, switches, matched: tracks.filter((t) => t.seen === end).length };
}
