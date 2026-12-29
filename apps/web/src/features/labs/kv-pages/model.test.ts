import { expect, it } from "vitest";

import { initial, layout } from "./model";

it("keeps a partial last page shared until the first write", () => {
  expect(layout(initial)).toMatchObject({ common: 13, empty: 3, mib: 2, copied: 0 });
  expect(layout({ ...initial, a: 1 })).toMatchObject({ common: 8, empty: 5, copied: 5, mib: 3 });
  expect(layout({ ...initial, a: 1, b: 1 }).pages.filter((p) => p.copy)).toHaveLength(1);
});
it("appends to an aligned prefix with no copy", () => {
  const result = layout({ ...initial, prefix: 16, a: 2, b: 3 });
  expect(result).toMatchObject({ common: 16, copied: 0, empty: 11, mib: 4 });
  expect(layout({ ...initial, shared: false })).toMatchObject({ common: 0, empty: 6, mib: 4 });
});
it("accounts for every physical slot", () => {
  for (const size of [4, 8])
    for (let prefix = 4; prefix <= 16; prefix++)
      for (let a = 0; a <= 8; a++) {
        const result = layout({ ...initial, size, prefix, a, b: 3 });
        expect(result.pages.reduce((n, p) => n + size - p.prefix - p.written, 0)).toBe(
          result.empty,
        );
      }
});

it("keeps the copy with the first writer", () => {
  const result = layout({ ...initial, a: 2, b: 1, first: "b" });
  expect(result.pages.find((p) => p.copy)?.owner).toBe("b");
});
