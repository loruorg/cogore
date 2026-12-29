import type { ResolvedPath } from "@cogore/study";
import { expect, it } from "vitest";
import { onward, pickNext } from "./next";

const path = (id: string, lessons: string[]) =>
  ({
    id,
    title: id.toUpperCase(),
    modules: [
      {
        id: "m",
        steps: lessons.map((name) => ({
          kind: "lesson",
          id: name,
          title: name,
          minutes: 5,
          href: `/lessons/${name}`,
        })),
      },
    ],
  }) as unknown as ResolvedPath;

it("finds the next step on the path of the learner and jumps over finished ones", () => {
  const options = onward([path("a", ["x", "y", "z"]), path("b", ["w", "x", "q"])], "x");
  expect(options.map((item) => item.path)).toEqual(["a", "b"]);
  expect(pickNext(options, null, () => false)?.key).toBe("lesson:y");
  expect(pickNext(options, "b", () => false)?.key).toBe("lesson:q");
  expect(pickNext(options, "a", (key) => key === "lesson:y")?.key).toBe("lesson:z");
  expect(pickNext(options, "b", () => true)).toBeUndefined();
  expect(onward([path("a", ["x"])], "none")).toEqual([]);
});
