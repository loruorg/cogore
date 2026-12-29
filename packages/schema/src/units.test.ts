import * as v from "valibot";
import { expect, test } from "vitest";
import {
  BoardMapSchema,
  PsSchema,
  UnitFamilySchema,
  UnitSchema,
  ZoneTypeSchema,
} from "../generated/validators.js";

test("picoseconds keep exact u64 decimal strings through browser validation", () => {
  for (const value of [
    "0",
    "1",
    "1680",
    "9007199254740993",
    "18446744073709551614",
    "18446744073709551615",
  ]) {
    expect(v.parse(PsSchema, value)).toBe(value);
    expect(JSON.parse(JSON.stringify(v.parse(PsSchema, value)))).toBe(value);
  }
  for (const value of [
    0,
    1680,
    null,
    "",
    "01",
    "+1",
    "-1",
    "1.0",
    "1e3",
    " 1",
    "1 ",
    "1\n",
    "18446744073709551616",
    "99999999999999999999",
    "100000000000000000000",
  ]) {
    expect(v.safeParse(PsSchema, value).success, String(value)).toBe(false);
  }
});

test("picoseconds enforce the u64 bound on every decimal prefix", () => {
  const limit = "18446744073709551615";
  for (let i = 0; i < limit.length; i++) {
    for (let digit = 0; digit <= 9; digit++) {
      const value = limit.slice(0, i) + digit + "9".repeat(limit.length - i - 1);
      expect(v.safeParse(PsSchema, value).success, value).toBe(
        value[0] !== "0" && BigInt(value) <= BigInt(limit),
      );
    }
  }
});

test("unit validators preserve bit and byte rate names as separate units", () => {
  for (const value of [
    "ps",
    "ns",
    "us",
    "ms",
    "s",
    "B",
    "kB",
    "MB",
    "GB",
    "TB",
    "bps",
    "kbps",
    "Mbps",
    "Gbps",
    "Tbps",
    "B/s",
    "kB/s",
    "MB/s",
    "GB/s",
    "TB/s",
    "m",
    "km",
  ]) {
    expect(v.parse(UnitSchema, value)).toBe(value);
  }
  for (const value of ["duration", "dataAmount", "bitRate", "byteRate", "distance"])
    expect(v.parse(UnitFamilySchema, value)).toBe(value);
  for (const value of ["KB", "MiB", "mbps", "Gbit/s", "bytes", "seconds", null])
    expect(v.safeParse(UnitSchema, value).success).toBe(false);
});

test("map and zone validators reject names outside the placement contract", () => {
  for (const name of [
    "die",
    "core",
    "numa",
    "datacenter",
    "row",
    "rack",
    "power",
    "region",
    "az",
    "vpc",
    "host",
  ])
    expect(v.parse(ZoneTypeSchema, `zone.${name}`)).toBe(`zone.${name}`);
  expect(v.parse(BoardMapSchema, { projection: "equirectangular" })).toEqual({
    projection: "equirectangular",
  });
  for (const map of [
    null,
    {},
    { projection: "mercator" },
    { projection: "equirectangular", zoom: 1 },
  ])
    expect(v.safeParse(BoardMapSchema, map).success).toBe(false);
  for (const zone of ["zone.pod", "zone", "rack", null])
    expect(v.safeParse(ZoneTypeSchema, zone).success).toBe(false);
});
