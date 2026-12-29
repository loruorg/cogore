type Step = { kind: string; difficulty: number };

/** Compare short rounds in priority order. Keep equal arrangements in the original
 * order so a practice seed breaks ties and a restored quiz has stable positions. */
function penalty(items: Step[]) {
  let triples = 0;
  let repeats = 0;
  let early = 0;
  for (const [i, item] of items.entries()) {
    if (item.kind === items[i - 1]?.kind) {
      repeats++;
      if (item.kind === items[i - 2]?.kind) triples++;
    }
    if (item.difficulty === 3 && i < items.length / 2) early++;
  }
  const peak = Math.floor((items.length * 2) / 3);
  return [
    items[0]?.difficulty ?? 0,
    triples,
    Number(items.at(-1)?.difficulty === 3),
    repeats,
    -(items[peak]?.difficulty ?? 0),
    items.at(-1)?.difficulty ?? 0,
    early,
  ];
}
function better(candidate: number[], best: number[]) {
  for (const [i, value] of candidate.entries()) {
    const other = best[i];
    if (other !== undefined && value !== other) return value < other;
  }
  return false;
}

export function pace<T>(items: readonly T[], describe: (item: T) => Step): T[] {
  const order = items.map((item) => ({ item, ...describe(item) }));
  // A local optimum can trap the only easy choice at one end. Try both directions.
  const forward = improve(order);
  const backward = improve([...order].reverse());
  const best = better(penalty(backward), penalty(forward)) ? backward : forward;
  return best.map(({ item }) => item);
}

/** Reversing a span preserves the variety inside it and changes the two joins. */
function improve<T extends Step>(order: T[]): T[] {
  let current = penalty(order);
  for (;;) {
    let best = current;
    let next = order;
    for (const [i, left] of order.entries()) {
      for (let j = i + 1; j < order.length; j++) {
        const right = order[j];
        if (!right || (left.kind === right.kind && left.difficulty === right.difficulty)) continue;
        const trial = [
          ...order.slice(0, i),
          ...order.slice(i, j + 1).reverse(),
          ...order.slice(j + 1),
        ];
        const score = penalty(trial);
        if (better(score, best)) {
          next = trial;
          best = score;
        }
      }
    }
    if (next === order) return order;
    order = next;
    current = best;
  }
}
