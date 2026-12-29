import { readFileSync } from "node:fs";
import * as v from "valibot";
import { expect, test } from "vitest";
import { LevelSpecSchema, SpanSchema } from "../generated/validators.js";

const legacy = JSON.parse(
  readFileSync(new URL("../../content/levels/signal/signal-01.json", import.meta.url), "utf8"),
);

test("span validators accept all six names and retain absent legacy fields", () => {
  expect(Object.hasOwn(v.parse(LevelSpecSchema, legacy) as Record<string, unknown>, "span")).toBe(
    false,
  );
  for (const span of ["chip", "node", "rack", "datacenter", "region", "planet"]) {
    expect(v.parse(SpanSchema, span)).toBe(span);
    expect((v.parse(LevelSpecSchema, { ...legacy, span }) as Record<string, unknown>).span).toBe(
      span,
    );
  }
});

test("span validators reject unknown names, null and a scale alias", () => {
  for (const span of [null, 42, "", "Region", "scale", "world", ["chip"]]) {
    expect(v.safeParse(SpanSchema, span).success).toBe(false);
    expect(v.safeParse(LevelSpecSchema, { ...legacy, span }).success).toBe(false);
  }
  expect(v.safeParse(LevelSpecSchema, { ...legacy, scale: "chip" }).success).toBe(false);
});
