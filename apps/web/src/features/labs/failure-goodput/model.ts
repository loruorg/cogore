// Independent exponential failures. Work and the blocking save can fail.
// Recovery costs three minutes and cannot fail. M is mean uptime in minutes.
export const save = 1,
  restart = 3;
export const uptime = (nodes: number) => (365 * 24 * 60 * 2) / nodes;
export function goodput(work: number, nodes: number) {
  const mean = uptime(nodes);
  // A failed attempt discards all work since the last complete save.
  // Expected elapsed time to a successful save includes every retry.
  return work / ((mean + restart) * Math.expm1((work + save) / mean));
}
export function optimum(nodes: number) {
  let best = 1;
  for (let work = 2; work <= 120; work++)
    if (goodput(work, nodes) > goodput(best, nodes)) best = work;
  return best;
}
// A single, fixed trace illustrates rollback separately from the expectation.
export function example(work: number) {
  const spans: {
    start: number;
    end: number;
    kind: "work" | "save" | "lost" | "restart" | "open";
  }[] = [];
  let start = 0,
    lost = 0;
  for (const end of [71, 164, 240]) {
    while (start + work + save <= end) {
      spans.push(
        { start, end: start + work, kind: "work" },
        { start: start + work, end: start + work + save, kind: "save" },
      );
      start += work + save;
    }
    if (end > start) spans.push({ start, end, kind: end === 240 ? "open" : "lost" });
    if (end < 240) {
      lost += Math.min(work, end - start);
      spans.push({ start: end, end: end + restart, kind: "restart" });
      start = end + restart;
    }
  }
  return { spans, lost };
}
