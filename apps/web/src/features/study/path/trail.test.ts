import { readdirSync, readFileSync } from "node:fs";
import { expect, it } from "vitest";

const study = new URL("../../../../../../packages/content/study/", import.meta.url);

it("has an emblem for the stone of each course and the head of each path", () => {
  const source = readFileSync(new URL("./Emblem.astro", import.meta.url), "utf8");
  const drawn = new Set([...source.matchAll(/id === "([a-z-]+)"/gu)].map(([, id]) => id));
  const ids = ["courses", "paths"].flatMap((folder) =>
    readdirSync(new URL(folder, study)).map((file) => file.replace(".yaml", "")),
  );
  expect(ids.length).toBeGreaterThan(0);
  expect(ids.filter((id) => !drawn.has(id))).toEqual([]);
});
