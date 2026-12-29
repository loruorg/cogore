import { expect, it } from "vitest";
import { trackFor } from "./tracks";

const paths = [
  {
    id: "pretraining",
    lessons: [
      ["intro", "math"],
      ["sets", "data"],
    ] as const,
  },
  { id: "design", lessons: [["design", "systems"]] as const },
].map(({ id, lessons }) => ({ id, lessons: [...lessons] }));

it("opens the first unfinished lesson's track in the current path", () => {
  const available = new Set(["math", "data", "systems"]);
  expect(trackFor(paths, "design", available, () => false)).toBe("systems");
  expect(trackFor(paths, null, available, (id) => id === "intro")).toBe("data");
  expect(trackFor(paths, "old", available, () => true)).toBe("math");
});

it("skips tracks that have no labs", () => {
  const available = new Set(["systems", "data"]);
  expect(trackFor(paths, null, available, () => false)).toBe("data");
});
