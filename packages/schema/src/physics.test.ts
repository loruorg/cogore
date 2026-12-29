import { readFileSync } from "node:fs";
import * as v from "valibot";
import { expect, test } from "vitest";
import {
  EthernetForwardSchema,
  GeoModeSchema,
  HardwareProfileSchema,
  MediumSchema,
  PhysicsCatalogSchema,
  PsSchema,
  RegionIdSchema,
} from "../generated/validators.js";

const source: Record<string, unknown> = JSON.parse(
  readFileSync(new URL("../../content/catalog/physics.json", import.meta.url), "utf8"),
);
const profiles = [
  {
    kind: "ethernetPort",
    id: "fixture.ethernet",
    rateBps: 400_000_000_000,
    fixedPs: "0",
    forward: { kind: "cutThrough", headerReadBytes: 64 },
  },
  { kind: "rawPort", id: "fixture.raw", rateBps: 1_000, fixedPs: "1" },
  { kind: "nicReceive", id: "fixture.nic", fixedPs: "500" },
  { kind: "stack", id: "fixture.stack", mode: "kernel", sendPs: "6250000", receivePs: "6250000" },
  {
    kind: "pcie",
    id: "fixture.pcie",
    generation: "gen4",
    laneRateBps: 16_000_000_000,
    codingDataBits: 128,
    codingWireBits: 130,
    fixedPs: "0",
  },
  { kind: "deviceDelay", id: "fixture.delay", fixedPs: "100" },
  {
    kind: "gpu",
    id: "fixture.gpu",
    hbmCapacityBytes: 1_099_511_627_776,
    hbmBytesPerSecond: 3_350_000_000_000,
    peerBytesPerSecond: 450_000_000_000,
    peerTotalBytesPerSecond: 900_000_000_000,
    transferFixedPs: "0",
    precisions: [{ precision: "bf16", operationsPerSecond: 1_000_000_000_000 }],
  },
];
function catalog() {
  return { ...structuredClone(source), profiles: structuredClone(profiles) };
}
function at(input: unknown, path: string): unknown {
  let value = input;
  for (const key of path.split("/").filter(Boolean)) {
    if (typeof value !== "object" || value === null) throw new Error(`Missing ${path}`);
    value = (value as Record<string, unknown>)[key];
  }
  return value;
}
function set(input: unknown, path: string, value: unknown) {
  const split = path.lastIndexOf("/");
  const parent = at(input, path.slice(0, split));
  if (typeof parent !== "object" || parent === null) throw new Error(`Missing ${path}`);
  (parent as Record<string, unknown>)[path.slice(split + 1)] = value;
}
function invalid(path: string, value: unknown) {
  const input = catalog();
  set(input, path, value);
  expect(v.safeParse(PhysicsCatalogSchema, input).success, `${path}: ${String(value)}`).toBe(false);
}

test("physics catalog and all seven profiles preserve exact wire values", () => {
  expect(v.parse(PhysicsCatalogSchema, source)).toEqual(source);
  expect(source.profiles).toEqual([]);
  const input = catalog();
  expect(v.parse(PhysicsCatalogSchema, input)).toEqual(input);
  for (const profile of profiles) expect(v.parse(HardwareProfileSchema, profile)).toEqual(profile);
  for (const forward of [
    { kind: "source" },
    { kind: "storeAndForward" },
    { kind: "cutThrough", headerReadBytes: 14 },
    { kind: "cutThrough", headerReadBytes: 64 },
  ])
    expect(v.parse(EthernetForwardSchema, forward)).toEqual(forward);
  for (const mode of ["kernel", "bypass", "rdma"]) {
    const changed = catalog();
    set(changed, "/profiles/3/mode", mode);
    expect(v.safeParse(PhysicsCatalogSchema, changed).success).toBe(true);
  }
  for (const generation of ["gen3", "gen4", "gen5", "gen6"]) {
    const changed = catalog();
    set(changed, "/profiles/4/generation", generation);
    expect(v.safeParse(PhysicsCatalogSchema, changed).success).toBe(true);
  }
});

test("physics scalar enums keep exact region membership and reject aliases", () => {
  const regions = JSON.parse(
    readFileSync(new URL("../../content/catalog/network.json", import.meta.url), "utf8"),
  ) as {
    regions: { id: string }[];
  };
  expect(regions.regions.map(({ id }) => id)).toEqual([
    "eu-central",
    "eu-west",
    "us-east",
    "us-west",
    "ap-northeast",
    "ap-southeast",
    "sa-east",
    "au-east",
  ]);
  for (const { id } of regions.regions) expect(v.parse(RegionIdSchema, id)).toBe(id);
  for (const medium of ["dac", "smf", "mmf", "hcf", "air", "vacuum"])
    expect(v.parse(MediumSchema, medium)).toBe(medium);
  for (const mode of ["distance", "buckets"]) expect(v.parse(GeoModeSchema, mode)).toBe(mode);
  for (const value of ["", null, 1, "EU-WEST", "eu-west-1", "eu-west\n"])
    expect(v.safeParse(RegionIdSchema, value).success).toBe(false);
  for (const value of ["fiber", "copper", "SMF", "air ", null])
    expect(v.safeParse(MediumSchema, value).success).toBe(false);
  for (const value of ["bucket", "auto", "Distance", null])
    expect(v.safeParse(GeoModeSchema, value).success).toBe(false);
});

test("schema one pins every physical constant", () => {
  for (const path of [
    "/schema",
    "/lightSpeedMps",
    "/sphereRadiusM",
    "/defaultRegionRouteFactorPpm",
    ...Array.from({ length: 6 }, (_, index) => `/media/${index}/groupIndexPpm`),
    ...[
      "preambleSfdBytes",
      "interFrameGapBytes",
      "macHeaderBytes",
      "fcsBytes",
      "minimumFrameBytes",
      "defaultMtuPayloadBytes",
    ].map((name) => `/ethernet/${name}`),
    ...["rack", "row", "hall", "campus"].map((name) => `/placementLengthsUm/${name}`),
  ])
    invalid(path, Number(at(catalog(), path)) + 1);
  const swapped = catalog();
  const media = at(swapped, "/media") as unknown[];
  [media[0], media[1]] = [media[1], media[0]];
  expect(v.safeParse(PhysicsCatalogSchema, swapped).success).toBe(true);
});

test("bounded catalog arrays reject duplicate keys, including different record values", () => {
  invalid("/media/1", at(catalog(), "/media/0"));
  invalid("/profiles/1/id", "fixture.ethernet");
  invalid("/profiles/6/precisions", [
    { precision: "bf16", operationsPerSecond: 1 },
    { precision: "bf16", operationsPerSecond: 2 },
  ]);
  for (const count of [0, 5, 7])
    invalid(
      "/media",
      Array.from({ length: count }, () => at(catalog(), "/media/0")),
    );
  for (const count of [512, 513]) {
    const input = catalog();
    set(
      input,
      "/profiles",
      Array.from({ length: count }, (_, index) => ({
        kind: "deviceDelay",
        id: `fixture.${index}`,
        fixedPs: "0",
      })),
    );
    expect(v.safeParse(PhysicsCatalogSchema, input).success).toBe(count === 512);
  }
  invalid("/profiles/6/precisions", []);
  const complete = catalog();
  set(
    complete,
    "/profiles/6/precisions",
    ["fp32", "fp16", "bf16", "int8", "int4"].map((precision) => ({
      precision,
      operationsPerSecond: 1,
    })),
  );
  expect(v.safeParse(PhysicsCatalogSchema, complete).success).toBe(true);
  invalid(
    "/profiles/6/precisions",
    Array.from({ length: 6 }, (_, index) => ({
      precision: "bf16",
      operationsPerSecond: index + 1,
    })),
  );
});

test("PCIe and GPU relation checks apply to standalone profiles and full catalogs", () => {
  invalid("/profiles/4/codingDataBits", 131);
  invalid("/profiles/6/peerTotalBytesPerSecond", 449_999_999_999);
  expect(v.safeParse(HardwareProfileSchema, { ...profiles[4], codingDataBits: 131 }).success).toBe(
    false,
  );
  expect(
    v.safeParse(HardwareProfileSchema, { ...profiles[6], peerTotalBytesPerSecond: 1 }).success,
  ).toBe(false);
  const equal = catalog();
  set(equal, "/profiles/4/codingDataBits", 130);
  set(equal, "/profiles/6/peerTotalBytesPerSecond", 450_000_000_000);
  expect(v.safeParse(PhysicsCatalogSchema, equal).success).toBe(true);
  for (const value of [0, 1025]) invalid("/profiles/4/codingWireBits", value);
  for (const value of [13, 65]) invalid("/profiles/0/forward/headerReadBytes", value);
});

test("UInt keeps safe integral Number values and rejects negative zero without coercion", () => {
  const paths = [
    "/schema",
    "/lightSpeedMps",
    "/sphereRadiusM",
    "/defaultRegionRouteFactorPpm",
    "/media/0/groupIndexPpm",
    "/ethernet/preambleSfdBytes",
    "/placementLengthsUm/rack",
    "/profiles/0/rateBps",
    "/profiles/0/forward/headerReadBytes",
    "/profiles/4/laneRateBps",
    "/profiles/4/codingDataBits",
    "/profiles/4/codingWireBits",
    "/profiles/6/hbmCapacityBytes",
    "/profiles/6/hbmBytesPerSecond",
    "/profiles/6/peerBytesPerSecond",
    "/profiles/6/peerTotalBytesPerSecond",
    "/profiles/6/precisions/0/operationsPerSecond",
  ];
  for (const path of paths)
    for (const value of [
      -0,
      -1,
      1.5,
      Number.NaN,
      Infinity,
      Number.MAX_SAFE_INTEGER + 1,
      "1",
      null,
      true,
    ])
      invalid(path, value);
  for (const spelling of ["1000", "1000.0", "1e3"]) {
    const input = catalog();
    set(input, "/profiles/1/rateBps", JSON.parse(spelling));
    expect(v.safeParse(PhysicsCatalogSchema, input).success).toBe(true);
  }
  const edge = catalog();
  set(edge, "/profiles/6/precisions/0/operationsPerSecond", Number.MAX_SAFE_INTEGER);
  set(edge, "/profiles/1/rateBps", 1_000_000_000_000_000);
  expect(v.safeParse(PhysicsCatalogSchema, edge).success).toBe(true);
  invalid("/profiles/1/rateBps", 1_000_000_000_000_001);
  invalid("/profiles/6/hbmCapacityBytes", 1_099_511_627_777);
});

test("fixed Ps uses a one-hour field bound and preserves the full u64 scalar", () => {
  const paths = [
    "/profiles/0/fixedPs",
    "/profiles/1/fixedPs",
    "/profiles/2/fixedPs",
    "/profiles/3/sendPs",
    "/profiles/3/receivePs",
    "/profiles/4/fixedPs",
    "/profiles/5/fixedPs",
    "/profiles/6/transferFixedPs",
  ];
  for (const path of paths) {
    for (const value of ["0", "1", "3599999999999999", "3600000000000000"]) {
      const input = catalog();
      set(input, path, value);
      expect(v.safeParse(PhysicsCatalogSchema, input).success).toBe(true);
    }
    for (const value of [
      0,
      null,
      "01",
      "-0",
      "1.0",
      "1e3",
      "1\n",
      "3600000000000001",
      "18446744073709551615",
    ])
      invalid(path, value);
  }
  expect(v.parse(PsSchema, "18446744073709551615")).toBe("18446744073709551615");
});

test("catalog records reject unknown fields, aliases, missing values and invalid IDs", () => {
  for (const path of [
    "",
    "/ethernet",
    "/placementLengthsUm",
    "/media/0",
    "/profiles/0",
    "/profiles/0/forward",
    "/profiles/6/precisions/0",
  ])
    invalid(`${path}/extra`, 1);
  for (const path of [
    "/profiles",
    "/profiles/0/forward",
    "/profiles/1/fixedPs",
    "/media",
    "/version",
  ])
    invalid(path, null);
  for (const [path, value] of [
    ["/profiles/0/kind", "switch"],
    ["/profiles/0/forward/kind", "cut-through"],
    ["/profiles/3/mode", "userspace"],
    ["/profiles/4/generation", "gen7"],
    ["/profiles/6/precisions/0/precision", "fp8"],
    ["/media/0/medium", "fiber"],
  ] as const)
    invalid(path, value);
  for (const kind of ["source", "storeAndForward"]) {
    invalid("/profiles/0/forward", { kind, headerReadBytes: 14 });
    expect(v.safeParse(EthernetForwardSchema, { kind, extra: 1 }).success).toBe(false);
  }
  for (const value of ["", "Upper", ".first", "a b", "a/b", "a\n", "a".repeat(81)])
    invalid("/profiles/0/id", value);
  for (const value of ["", "_first", "a b", "a\n", "A".repeat(65)]) invalid("/version", value);
  const edges = catalog();
  set(edges, "/version", "A".repeat(64));
  set(edges, "/profiles/0/id", "a".repeat(80));
  expect(v.safeParse(PhysicsCatalogSchema, edges).success).toBe(true);
  const missing = catalog();
  const raw = at(missing, "/profiles/1") as Record<string, unknown>;
  delete raw.fixedPs;
  expect(v.safeParse(PhysicsCatalogSchema, missing).success).toBe(false);
});
