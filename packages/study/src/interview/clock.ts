/**
 * The clock of a live round. It holds times and not ticks, so a hidden tab or a reload
 * loses nothing. All values are milliseconds.
 */
export interface RoundClock {
  /** The index of the phase that runs now. */
  phase: number;
  /** Time used in each phase, without the part that runs now. */
  spent: number[];
  /** When the running part started. Null while the round is paused. */
  since: number | null;
}

export const startClock = (phases: number, now: number): RoundClock => ({
  phase: 0,
  spent: Array.from({ length: phases }, () => 0),
  since: now,
});
/** The time used in each phase up to now. */
export const spentAt = (clock: RoundClock, now: number): number[] =>
  clock.spent.map((ms, index) =>
    index === clock.phase && clock.since !== null ? ms + Math.max(0, now - clock.since) : ms,
  );
export const pauseClock = (clock: RoundClock, now: number): RoundClock => ({
  ...clock,
  spent: spentAt(clock, now),
  since: null,
});
export const resumeClock = (clock: RoundClock, now: number): RoundClock =>
  clock.since === null ? { ...clock, since: now } : clock;
/** Goes to a phase, also back to an earlier one. A paused clock stays paused. */
export const goToPhase = (clock: RoundClock, phase: number, now: number): RoundClock => ({
  phase: Math.min(clock.spent.length - 1, Math.max(0, phase)),
  spent: spentAt(clock, now),
  since: clock.since === null ? null : now,
});
