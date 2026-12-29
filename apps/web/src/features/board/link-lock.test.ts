import type { BoardSnapshot } from "@cogore/schema";
import { expect, it } from "vitest";
import { linkLockState } from "./ConnectionFields";

const given = {
  connections: [{ id: "users-api", from: { node: "users" }, to: { node: "api" } }],
} as unknown as BoardSnapshot;
const link = (id: string, from: string, to: string) => ({
  id,
  from: { node: from },
  to: { node: to },
});

it("fixes the locked settings on a given link, by ID or by its two parts", () => {
  const byId = linkLockState(
    { given, lock: { props: ["latency", "bandwidth"], addedLinks: false } },
    link("users-api", "users", "api"),
  );
  expect(byId && [...byId.fields]).toEqual(["latency", "bandwidth"]);
  expect(byId?.added).toBe(false);
  const byParts = linkLockState(
    { given, lock: { props: ["latency"], addedLinks: false } },
    link("new-id", "users", "api"),
  );
  expect(byParts?.added).toBe(false);
});

it("covers a new link only with addedLinks, and nothing without a lock", () => {
  const added = link("api-db", "api", "db");
  expect(linkLockState({ given, lock: { props: ["latency"], addedLinks: false } }, added)).toBe(
    null,
  );
  expect(
    linkLockState({ given, lock: { props: ["latency"], addedLinks: true } }, added)?.added,
  ).toBe(true);
  expect(linkLockState(null, added)).toBe(null);
});
