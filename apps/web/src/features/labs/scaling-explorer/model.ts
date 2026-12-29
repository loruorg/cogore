/** Example dense fit. Parameters and tokens are counts. Exclude attention and KV reads. */
const a = 406.4,
  b = 410.7,
  alpha = 0.34,
  beta = 0.28,
  floor = 1.69;
export const training = 6e21;
export const loss = (n: number, d: number) => floor + a / n ** alpha + b / d ** beta;
export const optimum =
  (((a * alpha) / (b * beta)) * (training / 6) ** beta) ** (1 / (alpha + beta));
export const minimum = loss(optimum, training / (6 * optimum));

export function point(n: number) {
  const d = training / (6 * n);
  return {
    n,
    d,
    loss: loss(n, d),
    inference: 2 * n,
    pass: n < optimum && loss(n, d) <= minimum + 0.01,
  };
}

export function contour(n: number, level: number) {
  const gap = level - floor - a / n ** alpha;
  return gap > 0 ? (b / gap) ** (1 / beta) : Infinity;
}
