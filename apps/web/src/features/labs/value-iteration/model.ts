export const start = 15,
  exit = 4,
  discount = 0.93;
export const walls = [2, 7, 12, 16, 17];
const arrows = ["↑", "→", "↓", "←"];
export function solve(blocked: readonly number[], sweeps: number) {
  let values = Array<number>(20).fill(0);
  let moves = values.map(() => "");
  let change = 0;
  for (let n = 0; n < sweeps; n++) {
    change = 0;
    moves = moves.map(() => "");
    values = values.map((previous, i) => {
      if (i === exit || blocked.includes(i)) return 0;
      let best = 0;
      const next = [i - 5, i % 5 === 4 ? -1 : i + 1, i + 5, i % 5 === 0 ? -1 : i - 1];
      next.forEach((j, k) => {
        if (j < 0 || j >= 20 || blocked.includes(j)) return;
        const reward = j === exit ? 10 : 0;
        const q = reward + discount * (values[j] ?? 0);
        if (q > best) {
          best = q;
          moves[i] = arrows[k] ?? "";
        }
      });
      change = Math.max(change, best - previous);
      return best;
    });
  }
  return { values, moves, change, value: values[start] ?? 0 };
}
