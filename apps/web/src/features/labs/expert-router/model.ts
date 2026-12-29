export const experts = ["A", "B", "C", "D"];
// The router compares four logits per token. Ties go to the lower index.
export const logits = Array.from({ length: 12 }, (_, i) => {
  const first = i < 6 ? 0 : Math.floor((i - 6) / 2) + 1;
  const second = (i % 3) + 1;
  return experts.map((_, e) => (e === first ? 2 : e === second ? (i < 3 ? 1.8 : 1) : 0));
});
export type Router = { bias: number[]; manual: (number | null)[]; factor: number };
export const start = (): Router => ({
  bias: [0, 0, 0, 0],
  manual: logits.map(() => null),
  factor: 1,
});
export function route({ bias, manual, factor }: Router) {
  const capacity = Math.ceil((factor * logits.length) / experts.length);
  const counts = experts.map(() => 0);
  const tokens = logits.map((row, i) => {
    const scores = row.map((v, e) => v + (bias[e] ?? 0));
    const expert = manual[i] ?? scores.indexOf(Math.max(...scores));
    const slot = counts[expert] ?? 0;
    counts[expert] = slot + 1;
    return { expert, slot, dropped: slot >= capacity, scores };
  });
  const lost = tokens.filter((t) => t.dropped).length;
  return { tokens, counts, capacity, lost };
}
export function balance(state: Router) {
  const { counts } = route(state);
  return state.bias.map((b, i) => b + 0.15 * Math.sign(3 - (counts[i] ?? 0)));
}
