import { afterEach, expect, it, vi } from "vitest";
import { translator } from "../../lib/i18n-core";
import { loadGame, refreshGame, reward } from "../../state/game";
import { memoryDb, type Row, useDb } from "../../state/study-db";
import { monthHtml } from "./month";
import { weekHtml, weekTitle } from "./week";

const local = (date: number) => new Date(2027, 0, date, 12);
const day = (owner: string, date: number, device = "a"): Row => ({
  owner,
  kind: "day",
  key: `2027-01-0${date}/${device}`,
  value: { xp: 20, lessons: 1 },
  updatedAt: local(date).toISOString(),
  deleted: false,
  pending: 0,
});
const t = translator();

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

it("separates guest and account weeks even on the same day", async () => {
  vi.useFakeTimers({ toFake: ["Date"], now: local(8) });
  let owner = "";
  vi.stubGlobal("localStorage", { getItem: () => owner });
  const db = memoryDb();
  useDb(db);
  await db.put([
    day("", 4),
    day("other", 4),
    day("other", 4, "b"),
    day("other", 5),
    day("other", 7),
  ]);
  const guest = await refreshGame();
  expect(weekTitle(guest, t)).toBe("1 study day this week");
  owner = "other";
  const account = await loadGame();
  expect(account.calendar.week.days).toBe(3);
  expect(account.calendar.month.total.lessons).toBe(4);
  expect(weekHtml(account, t, "en")).toContain("Study on any 4 days");
  const result = await reward({ act: "review", remembered: false });
  expect(result.before.calendar.week.reached).toBe(false);
  expect(weekHtml(result.after, t, "en")).toContain("Weekly goal reached");
  expect(result.after.calendar.month.total.reviews).toBe(1);
  const picture = monthHtml(result.after.calendar, t);
  expect(picture).toContain("Save picture");
  expect(picture).not.toContain(owner);
  owner = "";
  expect((await loadGame()).calendar).toEqual(guest.calendar);
});

it("keeps progress visible without an impossible goal at the end of a week", async () => {
  vi.useFakeTimers({ toFake: ["Date"], now: local(10) });
  vi.stubGlobal("localStorage", { getItem: () => null });
  const db = memoryDb();
  useDb(db);
  await db.put([day("", 3), day("", 8)]);
  const game = await refreshGame();
  const html = weekHtml(game, t, "en");
  expect(html).toContain("You studied on 1 day last week.");
  expect(html).not.toContain("Study on any");
  expect(html.match(/aria-current="date"/g)).toHaveLength(1);
});
