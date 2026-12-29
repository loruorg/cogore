import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, it } from "vitest";
import { imageIds, inputs, labsRoot } from "./image-inputs";

const record = JSON.parse(readFileSync(join(labsRoot, "previews.json"), "utf8")) as Record<
  string,
  { source: string; sha256: string }
>;
it("has a preview for each lab", () => expect(Object.keys(record)).toEqual(imageIds));
for (const id of imageIds) {
  it(`${id} preview is current. Run node tools/lab-images.mjs to update it.`, () => {
    const preview = readFileSync(join(labsRoot, id, "preview.png"));
    expect(preview.length).toBeLessThanOrEqual(40000);
    expect(preview.readUInt32BE(16)).toBe(1200);
    expect(preview.readUInt32BE(20)).toBe(630);
    expect(record[id]?.source).toBe(inputs(id));
    expect(record[id]?.sha256).toBe(createHash("sha256").update(preview).digest("hex"));
  });
}
