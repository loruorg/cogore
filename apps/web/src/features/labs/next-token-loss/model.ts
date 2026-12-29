/** The prompt "The run failed because the" and five possible next tokens. */
export const prompt = "The run failed because the";
export const tokens = ["loss", "disk", "network", "scheduler", "cat"] as const;
export const start = [1.6, 2.1, 1.2, 0.3, -2.0] as const;
/** The document says "disk". */
export const target = 1;

export function softmax(scores: readonly number[], temperature = 1): number[] {
  const top = Math.max(...scores);
  const weights = scores.map((score) => Math.exp((score - top) / temperature));
  const total = weights.reduce((sum, weight) => sum + weight, 0);
  return weights.map((weight) => weight / total);
}
export const lossOf = (shares: readonly number[]) => -Math.log(shares[target] ?? 1);
/** The gradient of the loss for each score is the probability minus one for the true token. */
export const gradient = (shares: readonly number[]) =>
  shares.map((share, index) => share - (index === target ? 1 : 0));
