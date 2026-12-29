import * as v from "valibot";
import { describe, expect, it } from "vitest";
import fixtures from "../fixtures/path-shapes.json";
import { PathSelectionSchema, PathSpecSchema, PathWorkloadSchema } from "../generated/validators";

function changed(path: string, value: unknown) {
  const spec: unknown = structuredClone(fixtures.spec);
  const keys = path.split("/").slice(1);
  let row = spec as Record<string, unknown>;
  for (const key of keys.slice(0, -1)) row = row[key] as Record<string, unknown>;
  row[keys.at(-1) ?? ""] = value;
  return spec;
}

describe("closed Path wire shapes", () => {
  it("bounds every authored time while keeping future computed times outside this shape", () => {
    const timeNames = new Set([
      "horizonPs",
      "releasePs",
      "replyDelayPs",
      "firstReleasePs",
      "intervalPs",
      "alphaPs",
      "durationPs",
      "forwardPsPerSatellite",
      "forwardPsPerTower",
    ]);
    const covered = new Set<string>();
    function paths(value: unknown, prefix = ""): string[] {
      if (value === null || typeof value !== "object") return [];
      return Object.entries(value).flatMap(([key, item]) =>
        timeNames.has(key) ? [`${prefix}/${key}`] : paths(item, `${prefix}/${key}`),
      );
    }
    const cases = [
      ...fixtures.workloads.map((workload) => ({ ...fixtures.spec, workload })),
      ...fixtures.geometries.map((geometry) => ({ ...fixtures.spec, geometries: [geometry] })),
    ];
    for (const value of cases) {
      expect(v.safeParse(PathSpecSchema, value).success).toBe(true);
      for (const path of paths(value)) {
        const name = path.split("/").at(-1) ?? "";
        covered.add(name);
        for (const time of [
          "0",
          "1",
          "3600000000000000",
          "3600000000000001",
          "18446744073709551615",
        ]) {
          const changed: unknown = structuredClone(value);
          const keys = path.split("/").slice(1);
          let row = changed as Record<string, unknown>;
          for (const key of keys.slice(0, -1)) row = row[key] as Record<string, unknown>;
          row[name] = time;
          const valid =
            time === "1" ||
            time === "3600000000000000" ||
            (time === "0" && name !== "horizonPs" && name !== "durationPs");
          expect(v.safeParse(PathSpecSchema, changed).success, `${path}=${time}`).toBe(valid);
        }
      }
    }
    expect(covered).toEqual(timeNames);
  });

  it("allows the exact empty slot set for one compute-only stage", () => {
    const spec = structuredClone(fixtures.spec) as Record<string, unknown>;
    spec.pathSets = [{ id: "main", bindings: [] }];
    spec.workload = {
      kind: "pipeline",
      stages: [{ id: "compute", compute: { kind: "fixed", durationPs: "1" } }],
      microbatches: 1,
      firstReleasePs: "0",
    };
    expect(v.parse(PathSpecSchema, spec)).toEqual(spec);
  });
  it("keeps optional fields absent and round trips every workload shape", () => {
    expect(v.parse(PathSpecSchema, fixtures.spec)).toEqual(fixtures.spec);
    expect(v.parse(PathSelectionSchema, { controls: [] })).toEqual({ controls: [] });
    for (const workload of fixtures.workloads)
      expect(v.parse(PathWorkloadSchema, workload)).toEqual(workload);
  });

  it("rejects null optionals, extra fields, unknown kinds and invalid identity strings", () => {
    for (const path of [
      "/comparison",
      "/nodes/0/boardPartId",
      "/nodes/0/position",
      "/segments/0/boardConnectionId",
    ])
      expect(v.safeParse(PathSpecSchema, changed(path, null)).success, path).toBe(false);
    for (const [path, value] of [
      ["/kind", "Path"],
      ["/nodes/0/device", { kind: "endpoint", profileId: "port.400g" }],
      ["/nodes/0/id", "bad/id"],
      ["/physics/version", "1/2"],
      ["/physics/sha256", "A".repeat(64)],
      ["/resources/0/profileId", ".port"],
      ["/newField", true],
    ] as const)
      expect(v.safeParse(PathSpecSchema, changed(path, value)).success, path).toBe(false);
  });

  it("checks integer values, negative zero, bounds and exact time strings", () => {
    for (const value of [-0, -1, 0.5, Number.NaN, Number.POSITIVE_INFINITY, 1e15 + 1, "0", null])
      expect(v.safeParse(PathSpecSchema, changed("/geometries/0/lengthUm", value)).success).toBe(
        false,
      );
    for (const value of [0, 1, 1e15])
      expect(v.safeParse(PathSpecSchema, changed("/geometries/0/lengthUm", value)).success).toBe(
        true,
      );
    for (const value of [0, "0", "01", "3600000000000001", "18446744073709551616", null])
      expect(v.safeParse(PathSpecSchema, changed("/horizonPs", value)).success).toBe(false);
    for (const value of ["1", "3600000000000000"])
      expect(v.safeParse(PathSpecSchema, changed("/horizonPs", value)).success).toBe(true);
  });

  it("enforces bounded arrays and unique graph IDs without claiming valid references", () => {
    for (const [field, max] of [
      ["nodes", 128],
      ["geometries", 256],
      ["resources", 256],
      ["segments", 256],
      ["routes", 128],
      ["pathSets", 2],
    ] as const) {
      const item = fixtures.spec[field][0];
      expect(
        v.safeParse(PathSpecSchema, changed(`/${field}`, Array(max + 1).fill(item))).success,
      ).toBe(false);
      expect(v.safeParse(PathSpecSchema, changed(`/${field}`, [item, item])).success).toBe(false);
    }
    expect(
      v.safeParse(PathSpecSchema, changed("/routes/0/segments", ["wire", "wire"])).success,
    ).toBe(false);
  });

  it("uses the one delay target name and rejects repeated selection IDs", () => {
    const control = { kind: "distance", controlId: "distance", valueUm: 0 };
    expect(v.safeParse(PathSelectionSchema, { controls: [control, control] }).success).toBe(false);
    const profile = {
      kind: "profile",
      id: "stacks",
      target: { kind: "delay", segmentIds: ["send", "receive"] },
      allowedProfileIds: ["stack.kernel", "stack.bypass"],
    };
    expect(v.safeParse(PathSpecSchema, changed("/controls", [profile])).success).toBe(true);
    expect(
      v.safeParse(
        PathSpecSchema,
        changed("/controls", [{ ...profile, target: { kind: "delays", segmentIds: ["send"] } }]),
      ).success,
    ).toBe(false);
  });
});
