import { expect, it, vi } from "vitest";
import { deleteStudy } from "./study-data";
import { memoryDb, useDb } from "./study-db";

/** A Storage keeps its entries as own keys and its methods on the prototype. */
class MemoryStorage {
  [key: string]: unknown;
  getItem(key: string) {
    return Object.hasOwn(this, key) ? this[key] : null;
  }
  removeItem(key: string) {
    delete this[key];
  }
}

it("deletes open rounds and keeps other settings", async () => {
  useDb(memoryDb());
  const storage = Object.assign(new MemoryStorage(), {
    "cogore:interview-round:farmed-grader": "{}",
    "cogore:drill-clock": "off",
    "cogore:theme": "oxblood",
  });
  vi.stubGlobal("localStorage", storage);
  await deleteStudy();
  expect(Object.keys(storage)).toEqual(["cogore:theme"]);
});
