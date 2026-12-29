export function contribution(ratio: number, advantage: number, epsilon: number) {
  const raw = ratio * advantage;
  const limited = Math.max(1 - epsilon, Math.min(1 + epsilon, ratio)) * advantage;
  return { value: Math.min(raw, limited), flat: limited < raw };
}
export function objective(r: number, e: number) {
  const positive = contribution(r, 2, e),
    negative = contribution(r, -1, e);
  return { positive, negative, mean: (positive.value + negative.value) / 2 };
}
