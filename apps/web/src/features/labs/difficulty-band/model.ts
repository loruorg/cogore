import { random } from "../kit/motion";
export const rates = [0.98, 0.5, 0.02];
export const initial = [0, 0, 0, 0, 0, 1, 2, 2];
export const mixed = (p: number, n: number) => 1 - p ** n - (1 - p) ** n;
export function batch(tasks: number[], n: number, seed: number) {
  const draw = random(seed);
  const groups = tasks.map((k) => {
    const p = rates[k] ?? 0;
    const answers = Array.from({ length: n }, () => draw() < p);
    return {
      p,
      answers,
      contrast: answers.includes(true) && answers.includes(false),
      expected: mixed(p, n),
    };
  });
  return {
    groups,
    rate: groups.reduce((s, g) => s + g.p, 0) / groups.length,
    signal: groups.reduce((s, g) => s + g.expected, 0) / groups.length,
    observed: groups.filter((g) => g.contrast).length,
  };
}
