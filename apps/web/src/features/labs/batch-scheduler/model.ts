export const slots = 3;
export const initial = 8;
export const jobs = (length: number) => [length, 2, 3, 4, 2, 3, 2, 3, 4];
export interface Job {
  id: number;
  slot: number;
  start: number;
  end: number;
}

/** All prompts are ready. Each occupied slot writes one token per step. */
export function schedule(lengths: readonly number[], continuous: boolean) {
  const free = Array<number>(slots).fill(0);
  const runs: Job[] = [];
  for (const [id, length] of lengths.entries()) {
    const slot = continuous ? free.indexOf(Math.min(...free)) : id % slots;
    if (!continuous && slot === 0) free.fill(Math.max(...free));
    const start = free[slot] ?? 0;
    const end = start + length;
    runs.push({ id, slot, start, end });
    free[slot] = end;
  }
  const steps = Math.max(...free);
  const busy = lengths.reduce((sum, length) => sum + length, 0);
  return {
    runs,
    steps,
    busy,
    idle: steps * slots - busy,
    usage: steps ? busy / (steps * slots) : 0,
  };
}
