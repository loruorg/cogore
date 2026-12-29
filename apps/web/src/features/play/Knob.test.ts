import type { PartSpec, PropertySpec } from "@cogore/schema";
import { describe, expect, it } from "vitest";
import limiter from "../../../../../packages/content/catalog/parts/svc.ratelimit.json";
import { knobRange, knobStep, knobText, tuneKnobs } from "./Knob";
import { shortHelp } from "./Tray";

type NumberSpec = Extract<PropertySpec, { type: "number" }>;
const spec = (
  min: number,
  max: number,
  integer = false,
  unit: string | null = null,
): NumberSpec => ({
  type: "number",
  default: 1,
  min,
  max,
  integer,
  editable: true,
  unit,
});

describe("tune knobs", () => {
  const given = {
    parts: [
      { id: "users", type: "client.web", props: { connections: 10 } },
      {
        id: "limit",
        type: "svc.ratelimit",
        props: { burst: 1000, ramGb: 0.25, rateLimit: 6000, vcpu: 1 },
      },
    ],
  };
  const catalog = (type: string) =>
    type === "svc.ratelimit"
      ? (limiter as unknown as PartSpec)
      : ({ family: "clients", props: {} } as unknown as PartSpec);
  it("shows the level's tune controls only", () => {
    const level = { type: "tune", tuneControls: { parts: { limit: ["rateLimit"] } }, given };
    expect(tuneKnobs(level, "limit", catalog)).toEqual(["rateLimit"]);
    expect(tuneKnobs(level, "users", catalog)).toEqual([]);
  });
  it("else shows the settings the level sets, part settings first, server size last", () => {
    const level = { type: "tune", given };
    expect(tuneKnobs(level, "limit", catalog)).toEqual(["rateLimit", "burst", "vcpu", "ramGb"]);
    expect(tuneKnobs(level, "users", catalog)).toEqual([]);
  });
  it("leaves other level types alone", () => {
    expect(tuneKnobs({ type: "build", given }, "limit", catalog)).toBeNull();
  });
});

describe("knob values", () => {
  it("names the unit", () => {
    expect(knobText("rateLimit", spec(1, 1e8), 6000)).toBe("6,000 req/s");
    expect(knobText("ttlS", spec(0, 1e6), 30)).toBe("30 s");
    expect(knobText("vcpu", spec(0.05, 1024), 0.5)).toBe("0.5 vCPU");
  });
  it("uses a log range around the start value when the range is wide", () => {
    expect(knobRange(spec(1, 1e8), 6000)).toEqual({ lo: 375, hi: 96_000, log: true });
    expect(knobRange(spec(1, 5, true), 3)).toEqual({ lo: 1, hi: 5, log: false });
    expect(knobRange(spec(0, 1e7), 6000)).toEqual({ lo: 375, hi: 96_000, log: true });
  });
  it("steps by one for small whole numbers and by about a quarter else", () => {
    expect(knobStep(spec(1, 5, true), 3, 1)).toBe(4);
    expect(knobStep(spec(1, 5, true), 5, 1)).toBe(5);
    expect(knobStep(spec(1, 1e8, true), 6000, -1)).toBe(4800);
    expect(knobStep(spec(1, 1e8, true), 6000, 1)).toBe(7500);
    expect(knobStep(spec(0.05, 1024), 0.25, -1)).toBe(0.2);
  });
});

describe("dock card line", () => {
  it("prefers the sentence that says what the part does", () => {
    expect(
      shortHelp("An in-memory key-value store. It answers repeated reads in under a millisecond."),
    ).toBe("Answers repeated reads in under a millisecond.");
    expect(shortHelp("A relational database with tables, indexes, joins and transactions.")).toBe(
      "A relational database with tables, indexes, joins and transactions.",
    );
  });
});
