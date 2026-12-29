import { describe, expect, it } from "vitest";
import {
  cellTone,
  checkAt,
  DETECT_SETS,
  type DetectSet,
  detectLanes,
  detectValues,
  postureAt,
} from "./models/detect";
import {
  BACKLOG,
  DRAIN_SETS,
  type DrainSet,
  drainLanes,
  drainTime,
  drainValues,
  neededRate,
} from "./models/drain";
import {
  batchShare,
  connections,
  POOL_SETS,
  type PoolSet,
  poolRoutes,
  poolValues,
} from "./models/pool";
import { builds } from "./registry";
import { SET_WORDS } from "./words";

const word = (name: string) => name;
type Pt = readonly [number, number];

/** Every segment runs at 0, 45 or 90 degrees. */
function octilinear(route: readonly Pt[]) {
  for (let i = 1; i < route.length; i++) {
    const [ax, ay] = route[i - 1] as Pt;
    const [bx, by] = route[i] as Pt;
    const dx = Math.abs(bx - ax);
    const dy = Math.abs(by - ay);
    expect(dx < 1e-6 || dy < 1e-6 || Math.abs(dx - dy) < 1e-6).toBe(true);
  }
}

const count = <T>(list: readonly T[], value: T) => list.filter((item) => item === value).length;

describe("detect", () => {
  const set = (id: string) => DETECT_SETS[id] as DetectSet;
  const tones = (id: string, mode: number) =>
    Array.from({ length: set(id).cells }, (_, i) => cellTone(set(id), mode, i));

  it("drops a provider after 3 failed checks: 15 s or 3 s", () => {
    expect(detectValues("health-check-failover", 0, "en", word)).toMatchObject({
      checks: "3",
      window: "15",
    });
    expect(detectValues("health-check-failover", 1, "en", word).window).toBe("3");
    expect(count(tones("health-check-failover", 0), "hot")).toBe(15);
    expect(count(tones("health-check-failover", 1), "hot")).toBe(3);
    for (const mode of [0, 1]) {
      const failed = Array.from({ length: 40 }, (_, i) =>
        checkAt(set("health-check-failover"), mode, i),
      );
      expect(count(failed, "failed")).toBe(3);
    }
  });

  it("moves users after 3 checks of 10 s plus the TTL", () => {
    expect(detectValues("warm-standby-region", 0, "en", word).move).toBe("330");
    expect(detectValues("warm-standby-region", 1, "en", word).move).toBe("90");
    expect(count(tones("warm-standby-region", 0), "hot")).toBe(33);
    expect(count(tones("warm-standby-region", 1), "hot")).toBe(9);
  });

  it("keeps half of the traffic on the stopped edge for 60 s with GeoDNS", () => {
    expect(detectValues("anycast-failover", 0, "en", word)).toMatchObject({
      at: "0:10",
      avail: "62.5%",
    });
    expect(detectValues("anycast-failover", 1, "en", word).avail).toBe("100%");
    expect(count(tones("anycast-failover", 0), "part")).toBe(30);
    expect(count(tones("anycast-failover", 1), "part")).toBe(0);
  });

  it("serves stale copies in the outage, inside the age limits", () => {
    expect(detectValues("serve-stale", 0, "en", word)).toMatchObject({ fail: "4", age: "10" });
    expect(detectValues("serve-stale", 1, "en", word)).toMatchObject({ fail: "0", age: "25" });
    expect(count(tones("serve-stale", 1), "stale")).toBe(10);
    expect(detectValues("graceful-degradation", 0, "en", word).avail).toBe("33%");
    expect(detectValues("graceful-degradation", 1, "en", word)).toMatchObject({
      avail: "99.9%",
      age: "2.5",
      limit: "3",
    });
  });

  it("shows the parts during the fault, after the switch", () => {
    for (const s of Object.values(DETECT_SETS))
      for (const mode of [0, 1]) expect(postureAt(s, mode, s.still).down).toBe(true);
    expect(postureAt(set("health-check-failover"), 0, 39).route).toBe("backup");
    expect(postureAt(set("health-check-failover"), 0, 10).route).toBe("primary");
    expect(postureAt(set("anycast-failover"), 0, 10).route).toBe("split");
  });

  it("routes at 0, 45 and 90 degrees", () => {
    for (const s of Object.values(DETECT_SETS)) {
      const lanes = detectLanes(s);
      for (const lane of [lanes.in, lanes.out, lanes.up, lanes.upBack, lanes.down, lanes.downBack])
        octilinear(lane);
    }
  });
});

describe("drain", () => {
  const set = (id: string) => DRAIN_SETS[id] as DrainSet;

  it("drains 2 million jobs in 650 s with one consumer and 325 s with two", () => {
    expect(Math.round(drainTime(1))).toBe(650);
    expect(Math.round(drainTime(2))).toBe(325);
    expect(neededRate()).toBe(3334);
    expect(drainValues("backlog-drain-rate", 0, "en", word)).toMatchObject({
      rate: "3,077",
      need: "3,334",
      time: "650",
      deadline: "600",
    });
    expect(drainValues("backlog-drain-rate", 1, "en", word).time).toBe("325");
    // At the deadline, one consumer still has jobs, and they are late.
    const late = set("backlog-drain-rate").frame(0, set("backlog-drain-rate").still);
    expect(count(late.queue, "hot")).toBe(2);
    expect(count(set("backlog-drain-rate").frame(1, 23).queue, "")).toBe(20);
    expect(set("backlog-drain-rate").still * BACKLOG.step + BACKLOG.step).toBe(600);
  });

  it("bounds the wait by the buffer", () => {
    expect(drainValues("bounded-queue", 0, "en", word)).toMatchObject({
      rate: "2.3",
      wait: "72 minutes",
    });
    expect(drainValues("bounded-queue", 1, "en", word).wait).toBe("43 seconds");
    const small = set("bounded-queue").rows(1)[0] ?? [];
    expect(count(small, "on")).toBe(10);
    expect(count(small, "hot")).toBe(0);
  });

  it("moves the bad job aside after 3 tries", () => {
    expect(drainValues("dead-letter-queue", 0, "en", word)).toMatchObject({
      tries: "100",
      blocked: "99",
    });
    expect(drainValues("dead-letter-queue", 1, "en", word)).toMatchObject({
      tries: "3",
      blocked: "0",
    });
    const end = set("dead-letter-queue").frame(1, 19);
    expect(end.side[0]).toBe("bad");
    expect(count(end.done, "on")).toBe(20);
    expect(count(end.queue, "")).toBe(20);
    expect(set("dead-letter-queue").frame(0, 19).queue[0]).toBe("bad");
  });

  it("runs a 30 s job twice with a 5 s lease and once with heartbeats", () => {
    expect(drainValues("visibility-timeout", 0, "en", word).runs).toBe("2");
    expect(drainValues("visibility-timeout", 1, "en", word).runs).toBe("1");
    expect(count(set("visibility-timeout").rows(0)[1] ?? [], "hot")).toBe(25);
    expect(set("visibility-timeout").frame(0, 20).workers).toEqual(["on", "hot"]);
    expect(set("visibility-timeout").frame(1, 20).workers).toEqual(["on", ""]);
  });

  it("routes at 0, 45 and 90 degrees", () => {
    for (const s of Object.values(DRAIN_SETS)) {
      const lanes = drainLanes(s);
      for (const lane of [lanes.in, lanes.back, lanes.side]) octilinear(lane);
      for (const w of lanes.work) for (const lane of [w.to, w.back, w.done]) octilinear(lane);
    }
  });
});

describe("pool", () => {
  it("opens 240 connections against 200, or 80 through a pooler", () => {
    expect(connections(false)).toEqual({ asked: 240, open: 200, refused: 40 });
    expect(connections(true)).toEqual({ asked: 80, open: 80, refused: 0 });
    const [direct, pooled] = (POOL_SETS["connection-pooling"] as PoolSet).modes;
    expect(count(direct.callers.flat(), "hot")).toBe(8);
    expect(count(direct.slots, "on")).toBe(40);
    expect(count(pooled.slots, "on")).toBe(16);
    expect(poolValues("connection-pooling", 0, "en", word)).toMatchObject({
      open: "200",
      refused: "40",
    });
  });

  it("gives batch 80% of a shared pool and none of separate pools", () => {
    expect(batchShare(true)).toBeCloseTo(0.8);
    expect(poolValues("bulkheads", 0, "en", word)).toMatchObject({ batch: "2,400", taken: "80%" });
    expect(poolValues("bulkheads", 1, "en", word).taken).toBe("0%");
  });

  it("boots a cold sandbox in about 300 ms, or starts at once on a warm one", () => {
    expect(poolValues("sandboxed-code-execution", 0, "en", word).boot).toBe("300");
    expect(poolValues("sandboxed-code-execution", 1, "en", word)).toMatchObject({
      boot: "0",
      warm: "2",
    });
  });

  it("routes at 0, 45 and 90 degrees", () => {
    for (const s of Object.values(POOL_SETS)) {
      const routes = poolRoutes(s);
      if (routes.kind === "replicas") {
        for (const lane of [...routes.buses, ...routes.stubs, ...routes.links]) octilinear(lane);
        for (let r = 0; r < 12; r++) {
          octilinear(routes.path(r, true));
          octilinear(routes.path(r, false));
        }
      } else if (routes.kind === "split")
        for (const lane of [routes.checkout, routes.common, routes.shared, routes.own])
          octilinear(lane);
      else for (const lane of [routes.run, routes.answer]) octilinear(lane);
    }
  });
});

describe("round 4b builds", () => {
  const kinds = [
    ["detect", DETECT_SETS],
    ["drain", DRAIN_SETS],
    ["pool", POOL_SETS],
  ] as const;
  it("draws every set in both modes and has its set words", () => {
    for (const [kind, sets] of kinds) {
      for (const id of Object.keys(sets)) {
        expect(SET_WORDS[kind]?.[id]).toEqual(["m0", "m1"]);
        for (const mode of [0, 1]) {
          const figure = builds[kind].build("label", `${id}:${mode}`);
          expect(figure.svg).toContain(`data-set="${id}"`);
          expect(figure.svg).toContain(`data-mode="${mode}"`);
          expect(figure.svg).not.toMatch(/#[0-9a-f]{3,6}\b/i);
          const values = builds[kind].end("en", { m0: "A", m1: "B" }, `${id}:${mode}`);
          expect(values.mode).toBe(mode ? "B" : "A");
        }
      }
    }
  });
});
