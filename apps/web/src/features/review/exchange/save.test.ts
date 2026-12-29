import { createScheduler } from "@cogore/study/review";
import { expect, it, vi } from "vitest";
import { deleteStudy, exportStudy } from "../../../state/study-data";
import { memoryDb, useDb } from "../../../state/study-db";
import {
  pauseCard,
  readCards,
  removeCard,
  reviewItems,
  saveOwnCard,
  saveRating,
  undoRating,
} from "../../../state/study-review";
import { planImport } from "./save";

vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });
vi.mock("../../../state/signin-completion", () => ({}));

it("keeps imported data local through preview, save, change, rating, undo and deletion", async () => {
  const db = memoryDb();
  useDb(db);
  const scheduler = await createScheduler();
  const schedule = scheduler.rate("key", null, 3, Date.now());
  const card = {
    front: "Private front",
    back: "Private back",
    tags: ["private-tag"],
    images: [],
    guid: "private-guid",
    schedule,
  };
  const plan = planImport(await readCards(), [card, card], false);
  expect(plan).toMatchObject({ added: 1, updated: 0 });
  expect(await db.all("")).toHaveLength(0);
  await plan.save();
  const [item] = reviewItems([], await readCards());
  if (!item) throw new Error("Missing imported card");
  const { key } = item;
  expect(item.schedule).toBeNull();
  const update = planImport(await readCards(), [{ ...card, front: "Edited" }], true);
  expect(update).toMatchObject({ added: 0, updated: 1 });
  await update.save();
  expect((await readCards()).get(key)?.schedule).toEqual(schedule);
  await saveOwnCard({ front: card.front, back: card.back }, key);
  await pauseCard(key, true);
  const undo = await saveRating(item, 3, scheduler.rate(key, schedule, 3, Date.now()), Date.now());
  await undoRating(undo);
  const row = (await readCards()).get(key);
  expect(row).toMatchObject({
    paused: true,
    own: { front: card.front },
    imported: { tags: card.tags },
    schedule,
  });
  expect(JSON.stringify(await db.pending("", 100))).not.toMatch(/private/iu);
  expect(JSON.stringify(await exportStudy())).toContain(card.front);
  await removeCard(key);
  expect((await readCards()).size).toBe(0);
  expect(JSON.stringify(await db.all(""))).not.toMatch(/private/iu);
  await plan.save();
  await deleteStudy();
  expect(await db.all("")).toHaveLength(0);
});
