// One fixed slow rank. Each of the other ranks independently takes
// 160 ms with probability 1%, and 100 ms otherwise.
export function barrier(nodes: number, slow: number) {
  const tail = 1 - 0.99 ** (nodes - 1);
  const mean = slow + tail * Math.max(0, 160 - slow);
  const useful = (slow + (nodes - 1) * 100.6) / nodes;
  return { tail, mean, wait: 1 - useful / mean };
}
