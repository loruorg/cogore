export const initial = { length: 4096, width: 4096, ratio: 4 };
export const layers = 32,
  vocabulary = 128000;
export function decoder({ length, width, ratio }: typeof initial) {
  const hidden = Math.ceil((8 * width) / 3 / 256) * 256;
  const parts = [
    {
      name: "Feed-forward",
      params: layers * 3 * width * hidden,
      formula: `3 × ${width} × ${hidden} × 32`,
    },
    { name: "Vocabulary", params: vocabulary * width, formula: `128,000 × ${width}` },
    {
      name: "Projections",
      params: layers * 2 * width ** 2 * (1 + 1 / ratio),
      formula: `2 × ${width}² × (1 + 1/${ratio}) × 32`,
    },
    { name: "Attention", params: 0, formula: `6 × ${width} × (${length} + 1) × 32` },
  ].map((p) => ({ ...p, flops: p.params ? 6 * p.params : 6 * layers * width * (length + 1) }));
  const params = parts.reduce((sum, p) => sum + p.params, 0);
  const flops = parts.reduce((sum, p) => sum + p.flops, 0);
  return { parts, params, flops, hidden, passed: length + 1 > 3 * hidden };
}
// Partition each column in proportion to its two component areas.
export function areas(input: typeof initial, key: "params" | "flops") {
  const { parts } = decoder(input);
  const sizes = parts.map((p) => p[key]);
  const left = (sizes[0] ?? 0) + (sizes[1] ?? 0),
    right = (sizes[2] ?? 0) + (sizes[3] ?? 0);
  return sizes.map((size, i) => {
    const col = i < 2 ? left : right;
    const height = size / col;
    return {
      x: i < 2 ? 0 : left / (left + right),
      y: i % 2 ? 1 - height : 0,
      width: col / (left + right),
      height,
    };
  });
}
