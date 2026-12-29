import { createHash } from "node:crypto";
import { expect, it } from "vitest";
import { decodeLatencyNs, encodeLatencyNs, latencyToLegacyTenths } from "./display-latency";

it("keeps 80 ns and the distinct packet units", () => {
  expect(encodeLatencyNs(80)).toBe(1623);
  expect(Math.abs(decodeLatencyNs(1623, 2) - 80) / 80).toBeLessThan(0.01);
  expect(decodeLatencyNs(1623, 1)).toBe(162_300_000);
  expect(latencyToLegacyTenths(1623, 2)).toBe(0);
});

it("keeps every old word exact in the old text adapter", () => {
  const bytes = Buffer.alloc(65536 * 2);
  for (let value = 0; value <= 65535; value++) {
    expect(latencyToLegacyTenths(value, 1)).toBe(value);
    bytes.writeUInt16LE(encodeLatencyNs(decodeLatencyNs(value, 1)), value * 2);
  }
  expect(createHash("sha256").update(bytes).digest("hex")).toBe(
    "ca646d5b782d57a9dd6c08846b8c1456ff06adcf3eb59b5c30c5fbefd90c45db",
  );
});

it("bounds zero, large finite values and invalid inputs", () => {
  expect(encodeLatencyNs(-0)).toBe(0);
  expect(Object.is(encodeLatencyNs(-0), -0)).toBe(false);
  expect(encodeLatencyNs(0.001)).toBe(0);
  expect(encodeLatencyNs(1)).toBe(256);
  expect(encodeLatencyNs(Number.MAX_VALUE)).toBe(65535);
  expect(latencyToLegacyTenths(65535, 2)).toBe(65535);
  for (const value of [-1, Number.NaN, Number.POSITIVE_INFINITY, Number.NEGATIVE_INFINITY])
    expect(() => encodeLatencyNs(value)).toThrow("Invalid display latency");
  for (const value of [-1, 0.5, 65536, Number.NaN, Number.POSITIVE_INFINITY])
    expect(() => decodeLatencyNs(value, 2)).toThrow("Invalid display latency");
  expect(() => decodeLatencyNs(1, 3 as 2)).toThrow("Invalid display latency");
});
