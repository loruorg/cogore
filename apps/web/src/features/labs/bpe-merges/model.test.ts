import { expect, it } from "vitest";
import { bytes, label, merge, pairs } from "./model";

it("counts overlaps but merges each byte once", () => {
  const tokens = bytes("aaaaa");
  const pair = { left: "a", right: "a", count: 4 };
  expect(pairs(tokens)[0]).toEqual(pair);
  expect(merge(tokens, pair)).toEqual(["aa", "aa", "a"]);
});
it("breaks ties at the first occurrence and preserves byte boundaries", () => {
  expect(pairs(bytes("banana"))[0]).toEqual({ left: "a", right: "n", count: 2 });
  expect(pairs(["a", "bc", "ab", "c"])).toHaveLength(3);
  expect(pairs(bytes(""))).toEqual([]);
  expect(bytes("é")).toHaveLength(2);
  expect(label(bytes("é")[0] ?? "")).toBe("C3");
  expect(label(bytes("é").join(""))).toBe("é");
});
