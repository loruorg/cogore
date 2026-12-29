import { beforeEach, expect, it, vi } from "vitest";
import { memoryDb, type Row, type StudyDb } from "./study-db";
import { type Changes, exchange, type Item, StudyRefused } from "./study-sync";

vi.mock("./signin-completion", () => ({}));
let db: StudyDb;
beforeEach(() => {
  db = memoryDb();
});
const row = (key: string, second: number, extra: Partial<Row> = {}): Row => ({
  owner: "u",
  kind: "lesson",
  key,
  value: { n: second },
  updatedAt: new Date(second * 1000).toISOString(),
  deleted: false,
  pending: 1,
  ...extra,
});
const item = (key: string, second: number, n = second): Item => ({
  kind: "lesson",
  key,
  value: { n },
  updatedAt: new Date(second * 1000).toISOString(),
  deleted: false,
});
const reply = (items: Item[] = [], more = false): Changes => ({ cursor: "c1", items, more });

it("sends what waits once and keeps local rows on the device", async () => {
  await db.put([row("a", 1), row("test", 1, { kind: "local", pending: 0 })]);
  const send = vi.fn(async () => reply());
  expect(await exchange(db, "u", send)).toEqual({ changed: false, full: false });
  expect(send).toHaveBeenCalledWith(null, [item("a", 1)]);
  await exchange(db, "u", send);
  expect(send).toHaveBeenLastCalledWith("c1", []);
});
it("takes the version of the account when it wins", async () => {
  await db.put([row("a", 1)]);
  expect(await exchange(db, "u", async () => reply([item("a", 5)]))).toMatchObject({
    changed: true,
  });
  expect(await db.get("u", "lesson", "a")).toMatchObject({ value: { n: 5 }, pending: 0 });
});
it("keeps an edit that the learner makes during the request", async () => {
  await db.put([row("a", 1)]);
  let calls = 0;
  await exchange(db, "u", async () => {
    if (calls++) return reply();
    await db.put([row("a", 9)]);
    return reply([item("a", 5)]);
  });
  expect(calls).toBe(2);
  expect(await db.get("u", "lesson", "a")).toMatchObject({ value: { n: 9 }, pending: 0 });
});
it("reads all again after an expired cursor and drops what the account deleted", async () => {
  await db.put([
    row("old", 1, { pending: 0 }),
    row("kept", 1, { pending: 0 }),
    row("new", 2),
    row("sync", 1, { kind: "local", value: { cursor: "c0" }, pending: 0 }),
  ]);
  const send = vi.fn(async (cursor: string | null) => {
    if (cursor === "c0") throw new StudyRefused("expired");
    return reply([item("kept", 1), item("new", 2)]);
  });
  await exchange(db, "u", send);
  expect((await db.list("u", "lesson")).map((entry) => entry.key)).toEqual(["kept", "new"]);
});
it("splits a large upload", async () => {
  await db.put(Array.from({ length: 450 }, (_, i) => row(`l${i}`, 1)));
  const sizes: number[] = [];
  await exchange(db, "u", async (_cursor, items) => {
    sizes.push(items.length);
    return reply();
  });
  expect(sizes.reduce((a, b) => a + b)).toBe(450);
  expect(Math.max(...sizes)).toBeLessThanOrEqual(200);
});
it("a full account takes deletions first, then only gives rows", async () => {
  await db.put([row("new", 1), row("old", 1), row("gone", 2, { deleted: true })]);
  const calls: string[][] = [];
  const send = async (_cursor: string | null, items: Item[]) => {
    calls.push(items.map((entry) => entry.key));
    if (items.some((entry) => !entry.deleted)) throw new StudyRefused("full");
    return reply([item("other", 3)]);
  };
  const now = Date.UTC(2027, 0, 1);
  expect(await exchange(db, "u", send, now)).toEqual({ changed: true, full: true });
  expect(calls).toEqual([["gone"], ["new", "old"], []]);
  // The rows wait here, and the row of the other device arrived.
  expect((await db.pending("u", 9)).map((entry) => entry.key)).toEqual(["new", "old"]);
  expect(await db.get("u", "lesson", "other")).toBeDefined();
  // The next sync only reads. A deletion makes it try again at once.
  calls.length = 0;
  await exchange(db, "u", send, now + 1000);
  expect(calls).toEqual([[]]);
  await db.put([row("old", 4, { deleted: true })]);
  calls.length = 0;
  const room = async (_cursor: string | null, items: Item[]) => {
    calls.push(items.map((entry) => entry.key));
    return reply();
  };
  expect(await exchange(db, "u", room, now + 2000)).toMatchObject({ full: false });
  expect(calls).toEqual([["old"], ["new"]]);
});
it("tries a full account again after a day", async () => {
  await db.put([row("new", 1)]);
  const now = Date.UTC(2027, 0, 1);
  const refuse = async (_cursor: string | null, items: Item[]) => {
    if (items.length) throw new StudyRefused("full");
    return reply();
  };
  await exchange(db, "u", refuse, now);
  expect(await exchange(db, "u", async () => reply(), now + 86_400_000)).toMatchObject({
    full: false,
  });
  expect(await db.pending("u", 9)).toEqual([]);
});
