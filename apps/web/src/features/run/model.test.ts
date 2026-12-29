import { describe, expect, it } from "vitest";
import { causes, evidence, faults, groups } from "./incidents";
import {
  active,
  bestLoss,
  budget,
  dailySeed,
  duration,
  frame,
  metrics,
  type Policy,
  play,
  retained,
  type Setup,
  schedule,
  score,
  setups,
  standard,
  windowMinutes,
} from "./model";
import { decode, encode } from "./replay";
import { inspect } from "./search";

function finish(seed: number, policy: Policy, plan: Setup = standard, delay = 0) {
  let run = play(seed, plan);
  while (run.pending) {
    const info = run.pending.evidence;
    const pick = info.options.indexOf(policy(info));
    run = play(seed, plan, [...run.moves, { pick, delay }]);
  }
  return run;
}
describe("on call", () => {
  it("uses UTC and a stable schedule", () => {
    expect(dailySeed(new Date("2026-12-30T01:00:00+02:00"))).toBe(20261229);
    expect(schedule(20261229, standard)[0]).toEqual({
      at: 317,
      cause: "thermal",
      node: 58,
      rotation: 2,
      trip: true,
      tripNode: 38,
    });
  });
  it("holds each save for two minutes and bills the whole fleet", () => {
    expect([899, 900, 910, 919, 920, 930].map((v) => retained(v, standard))).toEqual([
      89.9, 90, 90, 90, 90, 91,
    ]);
    const m = metrics(standard, 920, 92);
    expect(m.tokens).toBe(90 * active(standard) * 60 * 2500);
    expect(m.wasted).toBe((2 * 1024 + 8 * 90) * 5);
    expect(budget).toBe(103219200);
    expect(m.loss).toBeLessThan(metrics({ ...standard, peak: 2 }, 920, 92).loss);
  });
  it("separates every pair on the dashboard", () => {
    expect(causes.length).toBeGreaterThanOrEqual(14);
    for (const [i, cause] of causes.entries()) {
      const info = evidence(cause, 1, false, i % 4);
      expect(info.options).toHaveLength(4);
      expect(info.options).toContain(faults[cause].repair);
      expect(inspect(info)).toBe(faults[cause].repair);
      expect(causes.filter((c) => faults[c].signal === info.signal)).toHaveLength(3);
      expect(groups[info.signal]).toHaveLength(3);
    }
  });
  it("lets an unresolved slow rank return on the same node", () => {
    const first = play(42).pending;
    if (!first) throw Error("Missing first alarm");
    const after = (policy: Policy) =>
      play(42, standard, [
        { pick: first.evidence.options.indexOf(policy(first.evidence)), delay: 0 },
      ]);
    const missed = after(() => "wait").pending;
    expect(missed?.evidence).toMatchObject({ repeat: true, node: first.evidence.node });
    expect(missed?.at).toBeLessThan(after(inspect).pending?.at ?? 0);
    expect(finish(42, inspect).work).toBeGreaterThan(finish(42, () => "wait").work);
  });
  it("bills slow work once, even when a worker trips during the slowdown", () => {
    const run = finish(20261229, () => "wait");
    const [alarm, trip, repeat] = run.events;
    expect(alarm?.kind).toBe("alarm");
    expect(trip?.kind).toBe("trip");
    expect(repeat).toMatchObject({ kind: "alarm", repeat: true });
    expect(alarm.waste).toBe((repeat.at - alarm.at - trip.minutes) * 0.5 * active(standard) * 5);
    const total = frame(run, duration).wasted;
    const events = run.events.reduce((sum, e) => sum + e.waste, 0);
    expect(total - events).toBeGreaterThanOrEqual(8 * duration * 5);
    expect(frame(run, duration).burned).toBe(budget);
  });
  it("replays every decision, including timeouts, and permits a different ending", () => {
    for (const delay of [0, 12, windowMinutes]) {
      const run = finish(0xffffffff, () => "wait", setups[26], delay);
      const code = encode(run);
      expect(decode(code)).toEqual(run);
      expect(decode(`${code}00`)).toBeUndefined();
      expect(decode(code.slice(0, -2))).toBeUndefined();
      expect(decode(code.replace(/^1/, "2"))).toBeUndefined();
      expect(decode(`${code.slice(0, -2)}zz`)).toBeUndefined();
      const takeover = play(run.seed, run.plan, run.moves.slice(0, 3));
      expect(takeover.pending?.at).toBe(run.events.filter((e) => e.kind === "alarm")[3]?.at);
    }
    for (const code of ["", "%", `1${"z".repeat(48)}`, `1${"0".repeat(500)}`])
      expect(decode(code)).toBeUndefined();
  });
  it("keeps the full trace consistent with the optimizer and all hours accounted for", () => {
    const winners = new Set<number>();
    for (let seed = 1; seed <= 100; seed++) {
      const best = bestLoss(seed);
      for (const plan of setups) {
        const result = score(seed, plan, schedule(seed, plan), inspect);
        expect(result.loss).toBeGreaterThanOrEqual(best);
        if (result.loss === best) winners.add(setups.indexOf(plan));
      }
      const run = finish(seed, inspect);
      expect(frame(run, duration).loss).toBe(
        score(seed, standard, schedule(seed, standard), inspect).loss,
      );
      expect(run.spans[0].start).toBe(0);
      expect(run.spans.at(-1)?.end).toBe(duration);
      expect(
        run.events.filter((e) => e.kind === "trip").every((e) => e.lost <= standard.interval),
      ).toBe(true);
      expect(
        run.spans.every((s, i) => s.start < s.end && (!i || run.spans[i - 1].end === s.start)),
      ).toBe(true);
    }

    expect(winners.size).toBeGreaterThan(4);
  });
});

it("returns to the costliest missed alert with the prior moves intact", async () => {
  const { retryPoint, takeover } = await import("./report");
  const run = finish(715, () => "wait");
  const missed = retryPoint(run);
  if (missed?.kind !== "alarm") throw new Error("Expected a missed alert.");
  const earlier = run.events.filter((e) => e.kind === "alarm" && e.at < missed.at);
  const replay = takeover(run, missed.at);
  expect(replay.moves).toEqual(run.moves.slice(0, earlier.length));
  expect(replay.pending).toMatchObject({ at: missed.at, cause: missed.cause });
  for (const event of run.events)
    if (event.kind === "alarm" && event.action !== faults[event.cause].repair)
      expect(missed.waste).toBeGreaterThanOrEqual(event.waste);
  expect(retryPoint(play(715))).toBeUndefined();
});
