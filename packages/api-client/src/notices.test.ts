import { readFileSync } from "node:fs";
import { expect, it } from "vitest";
import { isNoticeGeneration } from "./notices";

it("keeps exact generation strings through the full i64 range", () => {
  const schema = JSON.parse(
    readFileSync(new URL("../../../openapi.json", import.meta.url), "utf8"),
  );
  const pattern = new RegExp(schema.components.schemas.NoticeGeneration.pattern);
  for (const value of [
    "0",
    "1",
    "9007199254740993",
    "9223372036854775806",
    "9223372036854775807",
  ]) {
    expect(isNoticeGeneration(value), value).toBe(true);
    expect(pattern.test(value), value).toBe(true);
    expect(JSON.parse(JSON.stringify({ expectedGeneration: value })).expectedGeneration).toBe(
      value,
    );
  }
  for (const value of [
    "",
    "01",
    "-0",
    "+1",
    " 1",
    "1 ",
    "1\n",
    "1.0",
    "1e1",
    "9223372036854775808",
    "9999999999999999999",
  ]) {
    expect(isNoticeGeneration(value), value).toBe(false);
    expect(pattern.test(value), value).toBe(false);
  }
  // Check every decimal branch near the maximum, plus long exact values.
  const maximum = 9223372036854775807n;
  const candidates = new Set([maximum, maximum + 1n]);
  for (let power = 1n; power <= 1000000000000000000n; power *= 10n) {
    const boundary = (maximum / power) * power;
    for (const delta of [-1n, 0n, 1n, power - 1n, power]) candidates.add(boundary + delta);
  }
  for (const candidate of candidates) {
    const value = candidate.toString();
    const valid = candidate >= 0n && candidate <= maximum;
    expect(pattern.test(value), value).toBe(valid);
    expect(isNoticeGeneration(value), value).toBe(valid);
  }
  expect(isNoticeGeneration(1)).toBe(false);
});
