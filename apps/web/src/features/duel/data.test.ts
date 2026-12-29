import { describe, expect, it } from "vitest";
import {
  clockOffset,
  clockText,
  currentRating,
  type Duel,
  openDuel,
  outcomeOf,
  ratingChange,
  secondsLeft,
  sides,
  signed,
} from "./data";

const duel = (patch: Partial<Duel> = {}): Duel => ({
  id: "d1",
  levelRef: "signal-01",
  mode: "live",
  phase: "finished",
  ratingStatus: "rated",
  status: "finished",
  isGhost: false,
  winnerId: "me",
  practiceSeed: "4242",
  players: [
    { userId: "me", handle: "ana", ratingBefore: 1500, ratingAfter: 1512.4, score: 800 },
    { userId: "you", handle: "mira", ratingBefore: 1520, ratingAfter: 1508, score: 700 },
  ],
  ...patch,
});

describe("duel results", () => {
  it("reads the outcome from the server winner", () => {
    expect(outcomeOf(duel(), "me")).toBe("won");
    expect(outcomeOf(duel(), "you")).toBe("lost");
    expect(outcomeOf(duel({ winnerId: null }), "me")).toBe("draw");
    expect(outcomeOf(duel({ status: "cancelled" }), "me")).toBe("cancelled");
    expect(outcomeOf(duel({ status: "judging" }), "me")).toBe("pending");
  });
  it("orders sides and rounds the rating change", () => {
    const { mine, other } = sides(duel(), "you");
    expect(mine?.handle).toBe("mira");
    expect(other?.handle).toBe("ana");
    expect(ratingChange(mine)).toEqual({ before: 1520, after: 1508, delta: -12 });
    expect(ratingChange({ userId: "x", handle: "x", ratingBefore: 1500 })).toBeNull();
    expect([signed(12), signed(-8), signed(0)]).toEqual(["+12", "-8", "0"]);
  });
  it("finds the current rating and an open duel in newest-first history", () => {
    const history = [duel({ id: "d3", status: "cancelled" }), duel({ id: "d2" }), duel()];
    expect(currentRating(history, "me")).toBe(1512);
    expect(currentRating([], "me")).toBeNull();
    expect(openDuel([duel({ status: "building" }), duel()])?.status).toBe("building");
    expect(openDuel(history)).toBeUndefined();
  });
});

describe("duel clock", () => {
  it("counts down on server time, not the device clock", () => {
    const now = Date.parse("2026-10-12T10:00:00Z");
    const offset = clockOffset("2026-10-12T10:00:30Z", now);
    expect(offset).toBe(30_000);
    expect(secondsLeft("2026-10-12T10:04:00Z", offset, now)).toBe(210);
    expect(secondsLeft("2026-10-12T09:00:00Z", 0, now)).toBe(0);
    expect(secondsLeft(null, 0, now)).toBeNull();
    expect(clockText(210)).toBe("3:30");
    expect(clockText(9)).toBe("0:09");
  });
});
