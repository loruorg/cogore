export const causes = ["Bad batch", "Rate jump", "Overflow"] as const;
export const actions = ["Do nothing", "Skip batch", "Restore rate", "Reduce scale"] as const;
export type Cause = (typeof causes)[number];
export type Action = (typeof actions)[number];
export function trace(cause: Cause, action: Action) {
  // One principal direction of a quadratic. L = 2(x - y)^2.
  let x = 1;
  return Array.from({ length: 13 }, (_, step) => {
    const y = step === 5 && cause === "Bad batch" ? -20 : 0;
    const rate = cause === "Rate jump" && step >= 5 && action !== "Restore rate" ? 0.65 : 0.125;
    const scale = cause === "Overflow" && step >= 5 && action !== "Reduce scale" ? 2 ** 20 : 2 ** 9;
    const grad = 4 * (x - y);
    const overflow = Math.abs(grad) * scale > 65504;
    const state = { step, x, loss: 2 * (x - y) ** 2, norm: Math.abs(grad), rate, scale, overflow };
    if (!overflow && !(step === 5 && action === "Skip batch")) x -= rate * grad;
    return state;
  });
}
export const hint: Record<Cause, string> = {
  "Bad batch": "Skip the batch with target −20.",
  "Rate jump": "Above 0.5, the error grows.",
  Overflow: "Keep the scaled gradient below 65,504.",
};
