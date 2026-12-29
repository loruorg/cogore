import { describe, expect, it } from "vitest";
import {
  advance,
  buildSession,
  createScheduler,
  day,
  dayStart,
  forecast,
  type Grade,
  grades,
  isLeech,
  nextCard,
  type ReviewItem,
  readCards,
  retention,
  type Schedule,
  seedSchedules,
  splitGaps,
  without,
  writeCards,
} from "./index.ts";

const now = new Date(2027, 0, 12, 10).getTime();
const scheduler = await createScheduler();
const item = (key: string, extra: Partial<ReviewItem> = {}): ReviewItem => ({
  key,
  note: key,
  order: 0,
  schedule: null,
  ...extra,
});
const learned = (key: string, lastDaysAgo: number, grade: Grade = 3): Schedule =>
  scheduler.rate(key, null, grade, now - lastDaysAgo * day);
const options = {
  now,
  newPerDay: 20,
  recall: (schedule: Schedule) => scheduler.recall(schedule, now),
};

describe("schedule", () => {
  it("shows the same interval that a rating then gives", () => {
    let schedule: Schedule | null = null;
    let at = now;
    for (const grade of [3, 3, 1, 3, 4] as const) {
      const preview = scheduler.preview("card", schedule, at);
      const next = scheduler.rate("card", schedule, grade, at);
      expect(Date.parse(next.due) - at).toBe(preview[grade]);
      for (const other of grades.slice(1))
        expect(preview[other]).toBeGreaterThanOrEqual(preview[(other - 1) as Grade]);
      schedule = next;
      at = Date.parse(next.due);
    }
    expect(schedule).toMatchObject({ reps: 5, lapses: 1 });
    expect(JSON.parse(JSON.stringify(schedule))).toEqual(schedule);
  });
  it("a higher target retention gives shorter intervals", async () => {
    const strict = await createScheduler(0.95);
    const card = learned("card", 10);
    expect(strict.preview("card", card, now)[3]).toBeLessThan(
      scheduler.preview("card", card, now)[3],
    );
  });
  it("marks a leech after six lapses", () => {
    expect(isLeech({ ...learned("a", 1), lapses: 5 })).toBe(false);
    expect(isLeech({ ...learned("a", 1), lapses: 6 })).toBe(true);
  });
  it("seeds a skipped lesson with intervals of three weeks to three months", () => {
    const keys = ["a", "b", "c", "d", "e", "f", "g", "h"];
    const seeds = seedSchedules(keys, new Date(now).toISOString());
    const days = [...seeds.values()].map((seed) => seed.days).sort((a, b) => a - b);
    expect(days[0]).toBeGreaterThanOrEqual(21);
    expect(days[0]).toBeLessThan(30);
    expect(days.at(-1)).toBeLessThanOrEqual(90);
    expect(seedSchedules([...keys].reverse(), new Date(now).toISOString())).toEqual(seeds);
    const seed = seeds.get("a") as Schedule;
    expect(scheduler.recall(seed, Date.parse(seed.due))).toBeCloseTo(0.9, 1);
    expect(scheduler.rate("a", seed, 1, now + 30 * day).phase).toBe("relearning");
    expect(scheduler.rate("a", seed, 3, now + 30 * day).days).toBeGreaterThan(30);
  });
});

describe("session", () => {
  it("puts the weakest memory first and spreads new cards between reviews", () => {
    const items = [
      item("new1"),
      item("new2", { order: 1 }),
      item("fresh", { schedule: learned("fresh", 5) }),
      item("late", { schedule: learned("late", 60) }),
      item("later", { schedule: learned("later", 1) }),
      item("mid", { schedule: learned("mid", 20) }),
      item("old", { schedule: learned("old", 40) }),
    ];
    const { queue } = buildSession(items, options);
    expect(queue.filter((key) => !key.startsWith("new"))).toEqual(["late", "old", "mid", "fresh"]);
    expect(queue.filter((key) => key.startsWith("new"))).toEqual(["new1", "new2"]);
    expect(queue.indexOf("new1")).toBeLessThan(4);
  });
  it("puts one late review before many new cards", () => {
    const items = [
      ...["a", "b", "c", "d"].map((key, order) => item(key, { order })),
      item("late", { schedule: learned("late", 60) }),
    ];
    expect(buildSession(items, options).queue[0]).toBe("late");
  });
  it("counts the new cards of today against the limit", () => {
    const items = [
      item("done", { schedule: learned("done", 0) }),
      ...["a", "b", "c"].map((key, order) => item(key, { order })),
    ];
    expect(buildSession(items, { ...options, newPerDay: 3 }).queue).toEqual(["a", "b"]);
    expect(buildSession(items, { ...options, newPerDay: 0 }).queue).toEqual([]);
  });
  it("buries the other gaps of a sentence until the next day", () => {
    const items = [item("s#1", { note: "s" }), item("s#2", { note: "s" }), item("t")];
    expect(buildSession(items, options).queue).toEqual(["s#1", "t"]);
    const seen = [item("s#1", { note: "s", schedule: learned("s#1", 0) }), ...items.slice(1)];
    expect(buildSession(seen, options).queue).toEqual(["t"]);
  });
  it("keeps cards of one lesson apart", () => {
    const items = ["a1", "a2", "b1", "b2"].map((key, order) =>
      item(key, { order, lesson: key[0] as string }),
    );
    expect(buildSession(items, options).queue).toEqual(["a1", "b1", "a2", "b2"]);
  });
  it("leaves paused cards out", () => {
    expect(buildSession([item("a", { paused: true })], options).queue).toEqual([]);
  });
  it("brings a failed card back in the same session, and undo is the old session", () => {
    const start = buildSession([item("a"), item("b")], options);
    const failed = scheduler.rate("a", null, 1, now);
    const after = advance(start, "a", failed);
    expect(nextCard(after, now)).toBe("b");
    expect(nextCard(after, Date.parse(failed.due))).toBe("a");
    const alone = advance(after, "b", scheduler.rate("b", null, 4, now));
    expect(nextCard(alone, now)).toBe("a");
    expect(nextCard(start, now)).toBe("a");
    expect(nextCard(without(alone, new Set(["a"])), now)).toBeNull();
  });
  it("starts the study day at 4 in the morning", () => {
    expect(dayStart(new Date(2027, 0, 12, 3, 59).getTime())).toBe(
      new Date(2027, 0, 11, 4).getTime(),
    );
  });
});

describe("statistics", () => {
  it("forecasts late cards for today", () => {
    const late = { ...learned("a", 60) };
    const soon = { ...learned("b", 0), due: new Date(now + 3 * day).toISOString() };
    const counts = forecast([item("a", { schedule: late }), item("b", { schedule: soon })], now);
    expect(counts).toHaveLength(14);
    expect(counts[0]).toBe(1);
    expect(counts[3]).toBe(1);
  });
  it("measures retention on long-term cards of 30 days", () => {
    const at = (days: number) => new Date(now - days * day).toISOString();
    const log = [
      { card: "a", grade: 3 as const, phase: "review" as const, at: at(1) },
      { card: "b", grade: 1 as const, phase: "review" as const, at: at(2) },
      { card: "c", grade: 1 as const, phase: "new" as const, at: at(2) },
      { card: "d", grade: 1 as const, phase: "review" as const, at: at(40) },
    ];
    expect(retention(log, now)).toEqual({ reviews: 2, kept: 0.5 });
    expect(retention([], now).kept).toBeNull();
  });
});

describe("cards as text", () => {
  it("finds hidden parts with braces inside", () => {
    const texts = (source: string) =>
      splitGaps(source).map((part) => (part.hidden ? [part.text] : part.text));
    expect(texts("a {{$e^{\\text{loss}}$}} b {{c}}.")).toEqual([
      "a ",
      ["$e^{\\text{loss}}$"],
      " b ",
      ["c"],
      ".",
    ]);
    expect(texts("open {{ and {{}} and {x}")).toEqual(["open {{ and {{}} and {x}"]);
  });
  it("reads back what it writes", () => {
    const cards = [
      { front: "# of heads\nin\tGQA", back: "a \\ b\\n" },
      { front: "ln 2 is {{0.693}}", back: "" },
    ];
    expect(readCards(writeCards(cards))).toEqual({ cards, skipped: [] });
  });
  it("names the lines that hold no card", () => {
    expect(readCards("# note\n\nonly a front\nfront\tback\r\n")).toEqual({
      cards: [{ front: "front", back: "back" }],
      skipped: [3],
    });
  });
});
