import * as v from "valibot";
import { describe, expect, it } from "vitest";
import corpus from "../fixtures/path-json.json";
import type { LabSpec } from "../generated/content";
import { LabSpecSchema } from "../generated/validators";

const source = corpus.cases.find((entry) => entry.target === "spec" && entry.valid)?.expected;

describe("Path lab source contracts", () => {
  it("accepts every valid native source in the closed Path envelope", () => {
    for (const entry of corpus.cases.filter((entry) => entry.target === "spec" && entry.valid)) {
      const lab = { kind: "path", source: entry.expected };
      expect(v.parse(LabSpecSchema, lab), entry.name).toEqual(lab);
    }
    const kind: LabSpec["kind"] = "path";
    expect(v.parse(LabSpecSchema, { kind, source })).toEqual({ kind, source });
  });

  it("rejects extra authority fields and invalid Path envelope shapes", () => {
    for (const lab of [
      { kind: "path" },
      { kind: "path", source: null },
      { kind: "path-v1", source },
      { kind: "path", source, selection: {} },
      { kind: "path", source, par: {} },
      { kind: "path", source: { ...source, schema: 2 } },
      { kind: "path", source: { ...source, future: true } },
    ])
      expect(v.safeParse(LabSpecSchema, lab).success).toBe(false);
  });
});
