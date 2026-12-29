type Color = readonly number[];
export function mixColor(a: Color, b: Color, t: number): number[] {
  return [0, 1, 2].map((i) => (a[i] ?? 0) * (1 - t) + (b[i] ?? 0) * t);
}
function luminance(color: Color) {
  const channel = (x: number) => (x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4);
  return (
    channel(color[0] ?? 0) * 0.2126 +
    channel(color[1] ?? 0) * 0.7152 +
    channel(color[2] ?? 0) * 0.0722
  );
}
export function colorContrast(a: Color, b: Color) {
  const x = luminance(a),
    y = luminance(b);
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}
