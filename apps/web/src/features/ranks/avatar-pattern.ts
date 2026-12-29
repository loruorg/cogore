/**
 * Deterministic player avatars: a rounded square with a small trace pattern made
 * from the user id, in gray and white on the mask. Never initials, never a gradient.
 */

/** FNV-1a over the UTF-16 code units of the id. */
function hash(text: string): number {
  let value = 0x811c9dc5;
  for (let index = 0; index < text.length; index++) {
    value ^= text.charCodeAt(index);
    value = Math.imul(value, 0x01000193) >>> 0;
  }
  return value >>> 0;
}

/** A small seeded generator, so one id always draws the same pattern. */
function random(seed: number) {
  let state = seed || 1;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let next = Math.imul(state ^ (state >>> 15), 1 | state);
    next = (next + Math.imul(next ^ (next >>> 7), 61 | next)) ^ next;
    return ((next ^ (next >>> 14)) >>> 0) / 4_294_967_296;
  };
}

const GRID = [6, 10, 14, 18] as const;
const DIRECTIONS = [
  [1, 0],
  [1, 1],
  [0, 1],
  [-1, 1],
  [-1, 0],
  [-1, -1],
  [0, -1],
  [1, -1],
] as const;

export interface AvatarTrace {
  points: [number, number][];
  pad: [number, number];
}

/** At least 2 units from every edge of the rounded square. */
const inside = (x: number, y: number) =>
  x >= 4 && x <= 20 && y >= 4 && y <= 20 && x + y >= 11 && x + y <= 37 && Math.abs(x - y) <= 13;

/**
 * Up to three traces on a 24-unit grid: each starts at a grid point, runs one or two
 * steps, turns 45 degrees for one more step and ends on a pad. Every point stays inside the
 * rounded square.
 */
export function avatarTraces(id: string): AvatarTrace[] {
  const next = random(hash(id));
  const pick = (count: number) => Math.min(count - 1, Math.floor(next() * count));
  const traces: AvatarTrace[] = [];
  for (let attempt = 0; traces.length < 3 && attempt < 96; attempt++) {
    const start: [number, number] = [GRID[pick(4)], GRID[pick(4)]];
    const first = pick(8);
    const turn = (first + (next() < 0.5 ? 1 : 7)) % 8;
    const steps = [1 + pick(2), 1];
    const points: [number, number][] = [start];
    let [x, y] = start;
    for (const [index, direction] of [first, turn].entries()) {
      const [dx, dy] = DIRECTIONS[direction] ?? [1, 0];
      x += dx * 4 * (steps[index] ?? 1);
      y += dy * 4 * (steps[index] ?? 1);
      points.push([x, y]);
    }
    if (!points.every(([px, py]) => inside(px, py))) continue;
    const key = points.flat().join(",");
    if (traces.some((trace) => trace.points.flat().join(",") === key)) continue;
    traces.push({ points, pad: [x, y] });
  }
  return traces;
}
