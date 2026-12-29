export const initial = [true, true, false, false, false];
export function directions(angle: number) {
  return Array.from({ length: 5 }, (_, i) => {
    const a = ((i === 0 ? angle : i * 72) * Math.PI) / 180;
    return { x: Math.sin(a), y: -Math.cos(a) };
  });
}
// Tied linear encoder and rectified decoder. A direction can help or
// interfere with another even though each direction has unit norm.
export function decode(active: boolean[], angle: number) {
  const basis = directions(angle);
  const z = basis.reduce((p, d, i) => (active[i] ? { x: p.x + d.x, y: p.y + d.y } : p), {
    x: 0,
    y: 0,
  });
  const values = basis.map((d) => Math.max(0, d.x * z.x + d.y * z.y));
  const error = values.reduce((s, v, i) => s + (v - Number(active[i])) ** 2, 0) / values.length;
  return { z, values, error };
}
export function expected(p: number, angle: number) {
  let error = 0;
  for (let mask = 0; mask < 32; mask++) {
    const active = Array.from({ length: 5 }, (_, i) => Boolean(mask & (1 << i)));
    const on = active.filter(Boolean).length;
    error += p ** on * (1 - p) ** (5 - on) * decode(active, angle).error;
  }
  return error;
}
