export const initial = [true, false, true, false, false, true, false, true];
export function normalize(rewards: readonly boolean[]) {
  const count = rewards.filter(Boolean).length;
  const mean = count / rewards.length;
  const sigma = Math.sqrt(mean * (1 - mean));
  const advantage = rewards.map((r) => (sigma ? (Number(r) - mean) / sigma : 0));
  return { count, mean, sigma, advantage };
}
