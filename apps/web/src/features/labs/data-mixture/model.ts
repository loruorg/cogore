export const names = ["Web", "Books", "Code"];
export const available = [80, 10, 12]; // Billions of unique tokens.
export const budget = 100;
export function mix(left: number, right: number) {
  return [left, right - left, 100 - right].map((percent, i) => {
    const tokens = (budget * percent) / 100;
    const size = available[i] ?? 1;
    return { name: names[i], size, tokens, epochs: tokens / size };
  });
}
export function meetsGoal(sources: ReturnType<typeof mix>) {
  return sources.every(({ epochs }) => epochs <= 2) && (sources[2]?.tokens ?? 0) >= budget * 0.2;
}
