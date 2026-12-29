import { readFileSync } from "node:fs";
import * as v from "valibot";
import { expect, test } from "vitest";
import {
  ConceptTaxonomySchema,
  CorePathSchema,
  CoreProgressSchema,
} from "../generated/validators.js";

const taxonomy = JSON.parse(
  readFileSync(new URL("../../content/concepts/taxonomy.json", import.meta.url), "utf8"),
);
const path = JSON.parse(
  readFileSync(new URL("../../content/core/path.json", import.meta.url), "utf8"),
);

test("generated curriculum schemas accept the complete shipped contract", () => {
  expect(v.parse(ConceptTaxonomySchema, taxonomy)).toEqual(taxonomy);
  expect(v.parse(CorePathSchema, path)).toEqual(path);
});

test("core chapter arrays reject duplicate typed IDs through generated reference validators", () => {
  for (const field of ["levels", "opensWorlds"]) {
    const input = structuredClone(path);
    input.chapters[0][field][1] = input.chapters[0][field][0];
    expect(v.safeParse(CorePathSchema, input).success).toBe(false);
  }
});

test("curriculum wire rejects unknown IDs, policies, fields and missing chapters", () => {
  for (const mutate of [
    (input: typeof path) => {
      input.chapters[0].levels[0] = "signal-04";
    },
    (input: typeof path) => {
      input.chapters[0].opensWorlds[0] = "absent";
    },
    (input: typeof path) => {
      input.unlock.depth = "chapterComplete";
    },
    (input: typeof path) => {
      input.chapters.pop();
    },
    (input: typeof path) => {
      input.taxonomyVersion = 2;
    },
    (input: typeof path) => {
      input.extra = true;
    },
  ]) {
    const input = structuredClone(path);
    mutate(input);
    expect(v.safeParse(CorePathSchema, input).success).toBe(false);
  }
  const unknown = structuredClone(taxonomy);
  unknown.concepts[0].id = "token economics";
  expect(v.safeParse(ConceptTaxonomySchema, unknown).success).toBe(false);
});

test("core progress keeps typed IDs and rejects a prefix beyond the whole path", () => {
  const first = {
    passedPrefix: 0,
    next: "signal-01",
    unlockedCore: ["signal-01"],
    chapters: ["one-machine"],
    worlds: ["signal", "metal"],
    complete: false,
  };
  expect(v.parse(CoreProgressSchema, first)).toEqual(first);
  expect(v.safeParse(CoreProgressSchema, { ...first, passedPrefix: 42 }).success).toBe(false);
  expect(v.safeParse(CoreProgressSchema, { ...first, next: "signal-04" }).success).toBe(false);
});
