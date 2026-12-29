export type Kernel = "projection" | "attention";
// Multiplications count as two FLOPs per multiply-add. Optimistic traffic:
// read each BF16 input once and write the output once, with no intermediates.
// Projection B x 4096 x 4096. Attention evaluates B queries against a fixed
// cache of 4096 keys and values, with dimension 128, ignoring softmax FLOPs.
export const peak = 300,
  bandwidth = 2;
export function roof(batch: number, kernel: Kernel) {
  const width = kernel === "projection" ? 4096 : 128;
  const ops = kernel === "projection" ? 2 * batch * width ** 2 : 4 * batch * 4096 * width;
  const bytes =
    kernel === "projection"
      ? 2 * (width ** 2 + 2 * batch * width)
      : 2 * width * (2 * 4096 + 2 * batch);
  const intensity = ops / bytes;
  return {
    ops,
    bytes,
    intensity,
    rate: Math.min(peak, bandwidth * intensity),
    compute: intensity >= peak / bandwidth,
  };
}
