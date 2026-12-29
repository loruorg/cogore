import { type Move, play, type Run, type Setup, setups, windowMinutes } from "./model";

export function setupCode(plan: Setup) {
  return setups
    .findIndex(
      (p) => p.interval === plan.interval && p.spares === plan.spares && p.peak === plan.peak,
    )
    .toString(36);
}
export function readSetup(code: string) {
  return /^[a-q0-9]$/.test(code) ? setups[Number.parseInt(code, 36)] : undefined;
}

export function encode({ seed, plan, moves }: Run) {
  const choices = moves
    .map(({ pick, delay }) => (delay * 4 + pick).toString(36).padStart(2, "0"))
    .join("");
  return `1${seed.toString(36).padStart(7, "0")}${setupCode(plan)}${choices}`;
}
export function decode(code: string) {
  if (!/^1[a-z0-9]{8}(?:[a-z0-9]{2}){10,25}$/.test(code)) return;
  const seed = Number.parseInt(code.slice(1, 8), 36);
  const plan = readSetup(code[8]);
  if (seed > 0xffffffff || !plan) return;
  const moves: Move[] = [];
  for (let i = 9; i < code.length; i += 2) {
    const value = Number.parseInt(code.slice(i, i + 2), 36);
    const delay = Math.floor(value / 4);
    if (delay > windowMinutes) return;
    moves.push({ pick: value % 4, delay });
  }
  const run = play(seed, plan, moves);
  if (run.pending) return;
  let count = 0;
  for (const event of run.events) {
    if (event.kind === "trip") continue;
    if (event.move.delay === windowMinutes && event.action !== "wait") return;
    count++;
  }
  if (count === moves.length) return run;
}
