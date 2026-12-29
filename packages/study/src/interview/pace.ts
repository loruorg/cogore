import { pauseClock, type RoundClock, resumeClock, spentAt } from "./clock.ts";

/** A future start keeps the clock still even if the tab sleeps through the break. */
export const think = (clock: RoundClock, now: number) =>
  resumeClock(pauseClock(clock, now), now + 60_000);
export const timeUsed = (clock: RoundClock, now: number) =>
  spentAt(clock, now).reduce((a, b) => a + b, 0);

export function pressure(
  phase: number,
  phases: number,
  fraction: number,
  asked: number,
  checked: boolean,
  turns: number,
  available: number,
) {
  if (phase === 0) return !asked && !checked && fraction >= 0.5 ? "check" : undefined;
  // Save a new constraint for the second half, when there is a proposal to test.
  const first = Math.floor(phases / 2);
  if (phase < first || turns >= available) return;
  const due = phase - first + (fraction >= 0.5 ? 1 : 0);
  if (fraction >= 0.25 && turns < due) return "turn";
}
