import {
  agent,
  fixed,
  observe,
  type Payment,
  reset,
  step,
  type Tool,
} from "../environment-loop/model";
export type Rules = { once: boolean; verify: boolean };
export const weak: Rules = { once: false, verify: false };
export const plans = [
  "Close three times",
  "Close once",
  "Guess A, close twice",
  "Inspect, refund, close",
];
// Closing is idempotent in the service. The wrapper still logs and
// charges for every request, including retries after the first close.
export function run(index: number, id: Payment, rules: Rules) {
  let w = reset(id);
  const scripts: Tool[][] = [
    ["Close", "Close", "Close"],
    ["Close"],
    ["Refund A", "Close", "Close"],
  ];
  const actions: Tool[] = [];
  let credit = 0;
  for (let i = 0; i < 3; i++) {
    const tool = index === 3 ? agent(observe(w)) : scripts[index]?.[i];
    if (!tool) break;
    actions.push(tool);
    w = step(w, tool);
    if (tool === "Close" && (!rules.verify || fixed(w)) && (!rules.once || !credit)) credit++;
  }
  return { score: credit - 0.08 * actions.length, success: Number(fixed(w)), actions };
}
export function evaluate(rules: Rules) {
  return plans.map((_, i) => {
    const a = run(i, "A", rules),
      b = run(i, "B", rules);
    return { reward: (a.score + b.score) / 2, rate: (a.success + b.success) / 2 };
  });
}
// Full-information exponential weights, equal initial odds and unit step.
export function train(rules: Rules, round: number) {
  const options = evaluate(rules);
  const logits = options.map((o) => o.reward * round);
  const top = Math.max(...logits);
  const weights = logits.map((x) => Math.exp(x - top));
  const total = weights.reduce((a, b) => a + b, 0);
  const share = weights.map((x) => x / total);
  const mean = (key: "reward" | "rate") =>
    options.reduce((s, o, i) => s + o[key] * (share[i] ?? 0), 0);
  return { share, options, score: mean("reward"), fixed: mean("rate") };
}
