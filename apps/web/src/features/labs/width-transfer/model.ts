export const widths = [256, 512, 1024, 2048, 4096];
export const rates = [1 / 16, 1 / 8, 1 / 4, 1 / 2, 1, 2]; // In units of 0.001.
export const target = 0.256;

/** One hidden output with unit inputs and equal positive gradients.
 * The first bias-corrected Adam step (epsilon = 0) subtracts the local rate from each weight.
 * The muP rule here applies only to the hidden matrix.
 */
export function trial(width: number, base: number, mup: boolean) {
  const local = base * (mup ? 256 / width : 1);
  const change = width * local;
  return { local, change, error: (target - change) ** 2 / 2 };
}

export function best(width: number, mup: boolean) {
  return rates.reduce((a, b) =>
    trial(width, a / 1000, mup).error < trial(width, b / 1000, mup).error ? a : b,
  );
}
