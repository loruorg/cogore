import { type Action, actions, type Evidence, type Signal } from "./incidents";
import { draw, type Policy, schedule, score, setups } from "./model";

// These rules get the same counters and buttons as the player, without the cause.
export const inspect: Policy = ({ signal, readings: [a, b, c] }) => {
  switch (signal) {
    case "rank":
      return a > 85 ? "swap" : b > 1 ? "balance" : "cache";
    case "tail":
      return a > 0 ? "reroute" : b > 0 ? "defer" : "wait";
    case "norm":
      return c > 1 ? "rollback" : a === 0 ? "filter" : "wait";
    case "gap":
      return a > 0 ? "cursor" : b > 0 ? "isolate" : "wait";
    case "save":
      return a > 1 ? "store" : b > 0 ? "writer" : "wait";
    case "drop":
      return a > 0 ? "swap" : b > 1 ? "reroute" : "retry";
  }
};
const usual: Record<Signal, Action> = {
  rank: "swap",
  tail: "reroute",
  norm: "rollback",
  gap: "cursor",
  save: "store",
  drop: "retry",
};
const cheapest = ({ options }: Evidence) =>
  options.filter((a) => a !== "wait").sort((a, b) => actions[a] - actions[b])[0];

export function search(seeds: number) {
  const results = new Map<string, number>();
  for (const plan of setups) {
    const totals = new Map<string, number>();
    const policies: Record<string, Policy> = {
      inspect,
      cheapest,
      symptom: (e) => usual[e.signal],
      waitOnce: (e) => (e.repeat ? usual[e.signal] : "wait"),
      ...Object.fromEntries(
        Object.keys(actions).map((a) => [
          a,
          (e: Evidence) => e.options.find((o) => o === a) ?? "wait",
        ]),
      ),
      ...Object.fromEntries(
        [0, 1, 2, 3].map((i) => [`key${i + 1}`, (e: Evidence) => e.options[i]]),
      ),
    };
    for (let seed = 1; seed <= seeds; seed++) {
      const slots = schedule(seed, plan);
      let turn = 0;
      policies.random = (e) => e.options[draw(seed, 500 + turn++) % 4];
      for (const [name, policy] of Object.entries(policies)) {
        totals.set(name, (totals.get(name) ?? 0) + score(seed, plan, slots, policy).loss);
      }
    }
    for (const [name, total] of totals)
      results.set(name, Math.min(results.get(name) ?? Infinity, total / seeds));
  }
  return [...results].sort((a, b) => a[1] - b[1]);
}
