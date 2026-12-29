import * as v from "valibot";
import { describe, expect, it } from "vitest";
import { PackManifestSchema, PathPackResourcesSchema } from "../generated/validators";

const asset = (path: string) => ({ path, sha256: "0".repeat(64), bytes: 1 });
const manifest = {
  schema: 1,
  contentVersion: "test-pack",
  simVersion: "1.1.0",
  core: asset("test-pack/core.json"),
  locales: { en: asset("test-pack/en.json") },
};
const resources = {
  schema: 1,
  capability: "path-v1",
  contentVersion: manifest.contentVersion,
  simVersion: manifest.simVersion,
  core: manifest.core,
  catalogVersion: "path-1",
  physics: asset("path/physics.json"),
  partsExtension: asset("path/parts.json"),
  partMap: asset("path/map.json"),
  boardPolicies: asset("path/policies.json"),
  modules: {
    coreJs: asset("wasm/core.js"),
    coreWasm: asset("wasm/core.wasm"),
    labsJs: asset("wasm/labs.js"),
    labsWasm: asset("wasm/labs.wasm"),
  },
};

describe("Path resource record shapes", () => {
  it("keeps the optional Path asset absent and rejects a present null or open record", () => {
    expect(v.parse(PackManifestSchema, manifest)).toEqual(manifest);
    const withPath = { ...manifest, path: asset("path/resources.json") };
    expect(v.parse(PackManifestSchema, withPath)).toEqual(withPath);
    for (const path of [null, "path/resources.json", {}, { ...withPath.path, module: "other.js" }])
      expect(v.safeParse(PackManifestSchema, { ...manifest, path }).success).toBe(false);
  });

  it("requires schema 1 and the explicit Path capability", () => {
    expect(v.parse(PathPackResourcesSchema, resources)).toEqual(resources);
    for (const schema of [0, 2, 1.5, "1", null])
      expect(v.safeParse(PathPackResourcesSchema, { ...resources, schema }).success).toBe(false);
    for (const capability of ["path-v2", "work-queue-v2", "", null])
      expect(v.safeParse(PathPackResourcesSchema, { ...resources, capability }).success).toBe(
        false,
      );
    expect(v.safeParse(PathPackResourcesSchema, { ...resources, policy: {} }).success).toBe(false);
  });

  it("requires all four fixed module slots and every resource descriptor", () => {
    for (const slot of Object.keys(resources.modules)) {
      const modules: Record<string, unknown> = { ...resources.modules };
      delete modules[slot];
      expect(v.safeParse(PathPackResourcesSchema, { ...resources, modules }).success).toBe(false);
    }
    expect(
      v.safeParse(PathPackResourcesSchema, {
        ...resources,
        modules: { ...resources.modules, remote: asset("remote.js") },
      }).success,
    ).toBe(false);
    for (const field of ["core", "physics", "partsExtension", "partMap", "boardPolicies"]) {
      const value: Record<string, unknown> = { ...resources };
      delete value[field];
      expect(v.safeParse(PathPackResourcesSchema, value).success).toBe(false);
    }
    expect(v.parse(PathPackResourcesSchema, resources)).toEqual(resources);
  });
});
