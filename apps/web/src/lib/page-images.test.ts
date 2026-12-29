import { createHash } from "node:crypto";
import { readdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { expect, it } from "vitest";
import previews from "../features/previews/previews.json";
import { pageImage } from "./page-images";

const folder = resolve(import.meta.dirname, "../features/previews");
const study = resolve(import.meta.dirname, "../../../../packages/content/study");

it.each(Object.entries(previews))("%s has its checked preview", (id, { sha256, alt }) => {
  const png = readFileSync(join(folder, `${id}.png`));
  expect(createHash("sha256").update(png).digest("hex")).toBe(sha256);
  expect([png.readUInt32BE(16), png.readUInt32BE(20)]).toEqual([1200, 630]);
  expect(png.length).toBeLessThanOrEqual(80_000);
  expect(alt).not.toBe("");
});
it.each(["path", "course"])("draws a preview for each %s", (kind) => {
  expect(Object.keys(previews)).toContain(`${kind}s`);
  for (const file of readdirSync(join(study, `${kind}s`)).filter((name) => name.endsWith(".yaml")))
    expect(Object.keys(previews)).toContain(`${kind}-${file.replace(".yaml", "")}`);
});
it("gives other pages the home preview", () => {
  expect(pageImage("path-unknown")).toEqual(pageImage("home"));
});
