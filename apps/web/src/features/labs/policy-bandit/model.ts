import { random } from "../kit/motion";
export function gradient(p: number, pickB: boolean, baseline: boolean, bestB = true) {
  const a = bestB ? 1 : 3,
    b = 4 - a;
  const mean = baseline ? (1 - p) * a + p * b : 0;
  const left = -p * (a - mean),
    right = (1 - p) * (b - mean);
  return { push: pickB ? right : left, variance: p * (1 - p) * (left - right) ** 2, mean };
}
// One trainable logit, A fixed at zero. The same uniforms drive both runs.
export function sample(n: number, baseline: boolean, bestB = true) {
  const draw = random(42);
  let logit = 0;
  const history = [];
  for (let t = 0; t < n; t++) {
    const p = 1 / (1 + Math.exp(-logit)),
      pickB = draw() < p;
    const { push, mean } = gradient(p, pickB, baseline, bestB);
    history.push({ p, pickB, push, mean, reward: pickB === bestB ? 3 : 1 });
    logit += 0.35 * push;
  }
  const p = 1 / (1 + Math.exp(-logit));
  return { history, p, variance: gradient(p, false, baseline, bestB).variance };
}
