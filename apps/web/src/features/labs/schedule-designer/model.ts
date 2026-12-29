export const initial = { warmup: 16, decay: 80, peak: 0.14, cosine: true };
export type Schedule = typeof initial;

export function rate(s: Schedule, t: number) {
  if (t <= s.warmup) return (s.peak * t) / s.warmup;
  if (t <= s.decay) return s.peak;
  const phase = (t - s.decay) / (100 - s.decay);
  return s.peak * (s.cosine ? (1 + Math.cos(Math.PI * phase)) / 2 : 1 - phase);
}

/** f(x) = 5x². SGD starts at x=1. Independent gradient noise has mean 0 and variance 4. */
export function train(s: Schedule) {
  let square = 1;
  const losses = [5];
  for (let t = 1; t <= 100; t++) {
    const eta = rate(s, t);
    square = (1 - 10 * eta) ** 2 * square + 4 * eta ** 2;
    losses.push(5 * square);
    if (5 * square > 100) break;
  }
  const stopped = losses.length < 101;
  const loss = losses.at(-1) ?? 5;
  return { losses, loss, stopped, pass: !stopped && loss < 0.01 };
}
