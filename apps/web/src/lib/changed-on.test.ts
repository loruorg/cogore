import { describe, expect, it } from "vitest";
import { changedOn, commitDays } from "./changed-on";

describe("page dates", () => {
  it("keeps the newest day of each file", () => {
    const days = commitDays("\x002026-12-30\n\na.yaml\nb.yaml\n\x002026-12-28\n\na.yaml\nc.yaml\n");
    expect([...days]).toEqual([
      ["a.yaml", "2026-12-30"],
      ["b.yaml", "2026-12-30"],
      ["c.yaml", "2026-12-28"],
    ]);
  });
  it("gives no date to an unknown file", () => {
    expect(changedOn("packages/content/no-such-file.json")).toEqual({});
  });
});
