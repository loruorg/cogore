export const initial = 52;
export const capacity = 50,
  deadline = 200;
export const maxRate = 60;
/** One FIFO server, Poisson arrivals and exponential service. Times include service. */
export function queue(rate: number) {
  const room = capacity - rate;
  const stable = room > 0;
  const quantile = (p: number) =>
    stable ? (-1000 * Math.log1p(-p)) / room : Number.POSITIVE_INFINITY;
  // With no admission limit, the long-run share that meets a finite deadline falls to zero at overload.
  const onTime = stable ? -Math.expm1((-room * deadline) / 1000) : 0;
  const goodput = rate * onTime;
  return {
    stable,
    p50: quantile(0.5),
    p99: quantile(0.99),
    onTime,
    goodput,
    mean: stable ? rate / room : Number.POSITIVE_INFINITY,
  };
}
