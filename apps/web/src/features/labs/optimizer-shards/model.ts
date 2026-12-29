/** Persistent state in decimal GB. Adam has an FP32 master and two FP32 moments.
 * Both the parameter copy and the accumulated gradient use two bytes here. */
export function memory(stage: number, ranks: number, billions = 7) {
  const weights = (2 * billions) / (stage >= 3 ? ranks : 1);
  const gradients = (2 * billions) / (stage >= 2 ? ranks : 1);
  const adam = (12 * billions) / (stage >= 1 ? ranks : 1);
  return { weights, gradients, adam, total: weights + gradients + adam };
}
