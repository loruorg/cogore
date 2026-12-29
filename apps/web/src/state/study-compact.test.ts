import { expect, it, vi } from "vitest";
import { compact, keepDays, oldRows } from "./study-compact";
import { memoryDb, type Row, type StudyDb } from "./study-db";
import { exchange, type Item, type Send } from "./study-sync";

vi.mock("./signin-completion", () => ({}));
const day = 86_400_000;
const start = Date.UTC(2027, 0, 1);

/** The merge law of the API: the later time wins, and a page has 500 rows. */
function account() {
  const rows = new Map<string, Item & { rev: number }>();
  let rev = 0;
  const send: Send = async (cursor, items) => {
    for (const item of items) {
      const name = `${item.kind}/${item.key}`;
      const stored = rows.get(name);
      if (!stored || item.updatedAt > stored.updatedAt) rows.set(name, { ...item, rev: ++rev });
    }
    const from = Number(cursor ?? 0);
    const news = [...rows.values()].filter((row) => row.rev > from).sort((a, b) => a.rev - b.rev);
    const page = news.slice(0, 500);
    return {
      cursor: String(news.length > 500 ? page.at(-1)?.rev : rev),
      items: page.map(({ rev: _rev, ...item }) => item),
      more: news.length > 500,
    };
  };
  return { rows, send, live: () => [...rows.values()].filter((row) => !row.deleted) };
}
const entry = (key: string, at: number, value: object): Row => ({
  owner: "u",
  kind: "answer",
  key,
  value: { ...value, at: new Date(at).toISOString() },
  updatedAt: new Date(at).toISOString(),
  deleted: false,
  pending: 1,
});
const names = async (db: StudyDb) => (await db.list("u", "answer")).map((row) => row.key);

it("keeps the newest answer of a question, eight of a drill, and 60 days of ratings", () => {
  const now = start + 400 * day;
  const rows = [
    ...[1, 2, 3].map((n) =>
      entry(`q${n}`, start + n, { lesson: "a", question: "q", source: "lesson", correct: true }),
    ),
    ...Array.from({ length: 12 }, (_, n) =>
      entry(`d${n}`, start + n, { lesson: "a", question: "q", source: "drill", correct: true }),
    ),
    entry("review:old", now - (keepDays + 1) * day, { card: "c", grade: 3 }),
    entry("review:new", now - (keepDays - 1) * day, { card: "c", grade: 3 }),
  ];
  expect(
    oldRows(rows, now)
      .map((row) => row.key)
      .sort(),
  ).toEqual(["d0", "d1", "d2", "d3", "q1", "q2", "review:old"]);
});

it("two devices that compact apart agree after the sync", async () => {
  const server = account();
  const [a, b] = [memoryDb(), memoryDb()];
  const answer = { lesson: "a", question: "q", source: "lesson", correct: true };
  await a.put([entry("k1", start, answer), entry("k2", start + 1, answer)]);
  await exchange(a, "u", server.send);
  await exchange(b, "u", server.send);
  // Both are offline now. B has an old answer that A does not know.
  await b.put([entry("k3", start + 2, answer)]);
  await a.put([entry("review:r", start, { card: "c", grade: 3 })]);
  const now = start + 100 * day;
  await compact(a, "u", now);
  await compact(b, "u", now + day);
  expect(await names(a)).toEqual(["k2"]);
  expect(await names(b)).toEqual(["k3"]);
  for (const device of [a, b, a]) {
    await exchange(device, "u", server.send);
    await compact(device, "u", now + 2 * day);
    await exchange(device, "u", server.send);
  }
  expect(await names(a)).toEqual(["k3"]);
  expect(await names(b)).toEqual(["k3"]);
  expect(server.live().map((row) => row.key)).toEqual(["k3"]);
});

it("a guest keeps no deleted rows", async () => {
  const db = memoryDb();
  await db.put(
    [entry("review:r", start, { card: "c", grade: 3 })].map((row) => ({ ...row, owner: "" })),
  );
  await compact(db, "", start + 100 * day);
  expect(await db.all("")).toEqual([]);
});

/*
 * 3 years, 100 entries a day (70 ratings, 20 answers over 1,700 questions, 10 answers over
 * 34 drills), one of two devices each 3 days, one of them away for 80 days at a time.
 * Measured 2026-12-28: 6,000 rows and 0.78 MB of values are left of 109,500 rows. The limits
 * of an account are 50,000 rows and 20 MB.
 */
it("3 years of use leave 6,000 log rows and 0.8 MB, the same on both devices", async () => {
  const server = account();
  const devices = [memoryDb(), memoryDb()];
  let next = 0;
  const newest = new Map<string, string>();
  for (let d = 0; d < 1095; d++) {
    const away = d % 200 >= 120;
    const device = devices[!away && Math.floor(d / 3) % 2 ? 1 : 0] as StudyDb;
    const rows = Array.from({ length: 100 }, (_, n) => {
      const at = start + d * day + n * 60_000;
      const key = `${String(next++).padStart(9, "0")}-00-abcdefgh`;
      if (n < 70)
        return entry(`review:${key}`, at, {
          card: `lesson:distributed-training/card-${(next * 7) % 1500}`,
          grade: 3,
          phase: "review",
          track: "distributed",
        });
      const drill = n >= 90;
      const question = drill ? `drill-${(next * 5) % 34}` : `question-${(next * 13) % 1700}`;
      if (!drill) newest.set(question, key);
      return entry(key, at, {
        lesson: "distributed-training",
        question,
        correct: true,
        source: drill ? "drill" : "lesson",
        ms: 41_250,
      });
    });
    await device.put(rows);
    if (d % 3 === 2) {
      await compact(device, "u", start + d * day);
      await exchange(device, "u", server.send, start + d * day);
    }
  }
  const end = start + 1095 * day;
  for (const device of [...devices, ...devices]) {
    await compact(device, "u", end);
    await exchange(device, "u", server.send, end);
  }
  const live = server.live();
  const bytes = live.reduce((sum, row) => sum + JSON.stringify(row.value).length, 0);
  expect(live.length).toBeLessThan(6_500);
  expect(bytes).toBeLessThan(900_000);
  const keys = live.map((row) => row.key).sort();
  for (const device of devices) {
    expect(await names(device)).toEqual(keys);
    // No tombstone stays on a device.
    expect((await device.all("u")).filter((row) => row.deleted)).toEqual([]);
  }
  // The skip test still knows each question that the learner saw.
  const kept = new Set(keys);
  expect([...newest.values()].every((key) => kept.has(key))).toBe(true);
}, 60_000);
