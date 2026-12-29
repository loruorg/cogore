export const floor = 1.6;
export const target = 1024;
export const truth = (compute: number) => floor + 1.8 * compute ** -0.105;
const sigma = 0.04;
/** Fixed example draws of additive noise on log(loss - floor). */
export const runs = [0.04, 0, -0.06, 0.03, -0.02, 0.015].map((noise, i) => {
  const compute = 3 ** i;
  return { compute, loss: floor + (truth(compute) - floor) * Math.exp(noise) };
});
export function fit(data: readonly { compute: number; loss: number }[]) {
  const points = data.map(({ compute, loss }) => ({
    x: Math.log(compute),
    y: Math.log(loss - floor),
  }));
  const n = points.length;
  const meanX = points.reduce((sum, p) => sum + p.x / n, 0);
  const meanY = points.reduce((sum, p) => sum + p.y / n, 0);
  const xx = points.reduce((sum, p) => sum + (p.x - meanX) ** 2, 0);
  if (!xx || n < 2) throw new Error("Use two or more compute levels.");
  const slope = points.reduce((sum, p) => sum + (p.x - meanX) * (p.y - meanY), 0) / xx;
  function predict(compute: number) {
    const offset = Math.log(compute) - meanX;
    const logGap = meanY + slope * offset;
    // Pointwise 95% interval for the fitted log gap, assuming known Gaussian noise.
    const margin = 1.96 * sigma * Math.sqrt(1 / n + offset ** 2 / xx);
    return {
      loss: floor + Math.exp(logGap),
      low: floor + Math.exp(logGap - margin),
      high: floor + Math.exp(logGap + margin),
    };
  }
  return { exponent: -slope, predict };
}
