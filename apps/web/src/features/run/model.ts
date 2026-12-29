import {
  type Action,
  type Cause,
  causes,
  cost,
  type Evidence,
  evidence,
  faults,
  type Signal,
  signals,
} from "./incidents";

export const intervals = [45, 90, 150] as const;
export const reserves = [0, 1, 3] as const;
export const peaks = [2, 3, 4] as const;
export type Setup = {
  interval: (typeof intervals)[number];
  spares: (typeof reserves)[number];
  peak: (typeof peaks)[number];
};
export const setups = intervals.flatMap((interval) =>
  reserves.flatMap((spares) => peaks.map((peak) => ({ interval, spares, peak }))),
);
export const standard: Setup = { interval: 90, spares: 1, peak: 3 };
export const duration = 14 * 24 * 60;
export const windowMinutes = 30;
export const active = (plan: Setup) => 1024 - 8 * plan.spares;
const centsPerMinute = 5;
export const budget = duration * 1024 * centsPerMinute;
const efficiency = { 2: 0.982, 3: 1, 4: 1.035 };
const risk = { 2: 0, 3: 20, 4: 62 };
export const dailySeed = (now = new Date()) =>
  Number(now.toISOString().slice(0, 10).replaceAll("-", ""));

// Key each random stream separately so a branch never moves an unrelated failure.
export function draw(seed: number, key: number) {
  let x = (seed + Math.imul(key + 1, 0x9e3779b9)) >>> 0;
  x = Math.imul(x ^ (x >>> 16), 0x21f0aaad);
  x = Math.imul(x ^ (x >>> 15), 0x735a2d97);
  return (x ^ (x >>> 15)) >>> 0;
}
const bySignal = Object.fromEntries(
  signals.map((s) => [s, causes.filter((c) => faults[c].signal === s)]),
) as Record<Signal, Cause[]>;
type Slot = {
  at: number;
  cause: Cause | null;
  node: number;
  rotation: number;
  trip: boolean;
  tripNode: number;
};
export function schedule(seed: number, plan: Setup) {
  const deck = signals
    .slice(1)
    .sort((a, b) => draw(seed, signals.indexOf(a)) - draw(seed, signals.indexOf(b)));
  const order: Signal[] = ["rank", ...deck, ...deck.slice(1)];
  return Array.from({ length: 30 }, (_, i): Slot => {
    const roll = (field: number) => draw(seed, 16 + 8 * i + field);
    const group = order[Math.floor(i / 3)];
    const variants = bySignal[group];
    let cause: Cause | null = null;
    if (i % 3 === 0) {
      const index = (draw(seed, 8 + signals.indexOf(group)) + (i >= 18 ? 1 : 0)) % variants.length;
      cause = variants[index];
    } else if (i % 6 === 5 && roll(1) % 100 < risk[plan.peak]) cause = "unstable";
    const nodes = active(plan) / 8;
    return {
      at: 300 + i * 660 + (roll(0) % 121),
      cause,
      node: 1 + (roll(2) % nodes),
      rotation: roll(3) % 4,
      trip: roll(4) / 2 ** 32 < (active(plan) * 11) / (365 * 24 * 4),
      tripNode: 1 + (roll(5) % nodes),
    };
  });
}

export type Move = { pick: number; delay: number };
export type Prompt = { cause: Cause; at: number; ready: number; evidence: Evidence };
type EventBase = { at: number; node: number; lost: number; minutes: number; waste: number };
export type Incident = EventBase &
  (
    | { kind: "trip" }
    | {
        kind: "alarm";
        cause: Cause;
        action: Action;
        move: Move;
        repeat: boolean;
        containment: boolean;
      }
  );
type Span = { start: number; end: number; work: number; speed: number };
export type Run = {
  seed: number;
  plan: Setup;
  moves: Move[];
  pending: Prompt | null;
  events: Incident[];
  spans: Span[];
  work: number;
};
export type Policy = (info: Evidence) => Action;

const cycle = (plan: Setup) => (plan.interval + 2) * 10;
// Work includes time in the blocking writer. Only a completed write can advance the restore point.
export function retained(work: number, plan: Setup) {
  const block = cycle(plan);
  return (
    (Math.floor(work / block) * plan.interval * 10 + Math.min(work % block, plan.interval * 10)) /
    10
  );
}
export function metrics(plan: Setup, work: number, elapsed: number) {
  const minutes = retained(work, plan);
  const gpuMinutes = active(plan) * minutes;
  const tokens = Math.round(gpuMinutes * 60 * 2500);
  const loss = 1.36 + 2.75 / Math.sqrt(1 + (tokens * efficiency[plan.peak]) / 140e9);
  const burned = elapsed * 1024 * centsPerMinute;
  const wasted = burned - Math.round(gpuMinutes * centsPerMinute);
  return { tokens, loss, burned, wasted, share: elapsed ? gpuMinutes / (1024 * elapsed) : 0 };
}

function simulate(seed: number, plan: Setup, slots: Slot[], moves: Move[], policy?: Policy) {
  const events: Incident[] = [];
  const spans: Span[] = [];
  const run: Run = { seed, plan, moves, pending: null, events, spans, work: 0 };
  let time = 0;
  const advance = (end: number, speed = 10) => {
    if (!policy && time < end) spans.push({ start: time, end, work: run.work, speed });
    run.work += (end - time) * speed;
    time = end;
  };
  const rewind = (age: number) => {
    const before = retained(run.work, plan);
    run.work = Math.floor(Math.max(0, run.work - 10 * age) / cycle(plan)) * cycle(plan);
    return before - retained(run.work, plan);
  };
  let service: number[] = [];
  let follow: Cause | null = null;
  let followNode = 0;
  let index = 0;
  const charge = (minutes: number) => Math.round(minutes * active(plan) * centsPerMinute);
  for (const [i, slot] of slots.entries()) {
    advance(slot.at);
    const repeat = follow !== null;
    const cause: Cause | null = follow ?? slot.cause;
    const node: number = repeat ? followNode : slot.node;
    follow = null;
    let speed = 10;
    const end = slots[i + 1]?.at ?? duration;
    const eventIndex = events.length;
    if (cause) {
      const ready = plan.spares - service.filter((t) => t > time).length;
      const info = evidence(cause, node, repeat, slot.rotation);
      const move = policy ? { pick: info.options.indexOf(policy(info)), delay: 0 } : moves[index];
      if (!move) {
        run.pending = { cause, at: time, evidence: info, ready };
        return run;
      }
      const { repair, speed: degraded, signal } = faults[cause];
      const action = info.options[move.pick];
      const wrong = action !== repair && repair !== "wait";
      const containment = wrong && (repeat || i % 3 !== 0);
      if (wrong && !containment) {
        follow = cause;
        followNode = node;
      }
      if (wrong) speed = degraded;
      // A device or data fault can predate the alarm. Never publish the suspect interval.
      const lost =
        repeat || degraded !== 0
          ? 0
          : rewind(signal === "drop" ? 0 : cause === "unstable" ? 330 : 120);
      const minutes = move.delay + cost(action, ready) + (containment ? cost(repair, ready) : 0);
      if (!policy)
        events.push({
          kind: "alarm",
          at: time,
          node,
          cause,
          action,
          move,
          minutes,
          lost,
          repeat,
          containment,
          waste: charge(minutes + lost),
        });
      index++;
      advance(time + minutes, 0);
    }
    let restart = 0;
    if (slot.trip) {
      advance(slot.at + 330, speed);
      service = service.filter((t) => t > time);
      const ready = plan.spares - service.length;
      restart = cost("swap", ready);
      if (ready) service.push(time + 1440);
      const lost = rewind(0);
      if (!policy)
        events.push({
          kind: "trip",
          at: time,
          node: slot.tripNode,
          lost,
          minutes: restart,
          waste: charge(restart + lost),
        });
      advance(time + restart, 0);
    }
    // Attribute an interrupted slowdown only to the time outside either repair.
    const alarm = events[eventIndex];
    if (alarm?.kind === "alarm" && speed < 10) {
      const exposed = end - slot.at - alarm.minutes - restart;
      alarm.waste += charge((exposed * (10 - speed)) / 10);
    }
    advance(end, speed);
  }
  return run;
}
export function play(seed: number, plan = standard, moves: Move[] = []) {
  return simulate(seed, plan, schedule(seed, plan), moves);
}
export function score(seed: number, plan: Setup, slots: Slot[], policy: Policy) {
  return metrics(plan, simulate(seed, plan, slots, [], policy).work, duration);
}

// For a fixed setup all restores round down monotonically. A missed repair loses at
// least 40% of the slot (at least 540 min, less at most 98 min of automatic restart).
// This costs more than the longest immediate repair. Only automatic trips hold spares.
export function bestLoss(seed: number) {
  return Math.min(
    ...setups.map((plan) => {
      const slots = schedule(seed, plan);
      const answers = slots.flatMap((s) => (s.cause ? [faults[s.cause].repair] : []));
      let i = 0;
      return score(seed, plan, slots, () => answers[i++]).loss;
    }),
  );
}

export function frame(run: Run, minute: number) {
  const { plan, pending } = run;
  const span = run.spans.findLast((s) => s.start <= minute);
  const waiting = pending && minute >= pending.at;
  const work = span ? span.work + (Math.min(minute, span.end) - span.start) * span.speed : 0;
  const saving = work % cycle(plan) >= plan.interval * 10;
  const speed = waiting || saving || !span ? 0 : span.speed;
  const values = metrics(plan, work, minute);
  const gap = waiting && pending.evidence.signal === "gap";
  return {
    ...values,
    samples: gap ? { train: values.loss - 0.06, valid: values.loss + 0.18 } : null,
    speed,
    saving,
    rate: (active(plan) * 2500 * speed) / 10,
  };
}
export const day = (time: number) => Math.min(14, 1 + Math.floor(time / 1440));
