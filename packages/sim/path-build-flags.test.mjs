import assert from "node:assert/strict";
import test from "node:test";
import { pathRustFlags } from "./path-build-flags.mjs";

const version = `commit-hash: ${"a".repeat(40)}\n`;
test("Path flags preserve encoded options and use stable short source names", () => {
  const flags = pathRustFlags({
    version,
    registryDirs: ["/cargo/z", "/cargo/a"],
    encoded: '--cfg\x1ffeature="flag with space"',
    plain: "ignored",
  });
  assert.deepEqual(flags.slice(0, 4), [
    "--cfg",
    'feature="flag with space"',
    "-C",
    "target-feature=-simd128",
  ]);
  assert.deepEqual(flags.slice(5, 7), [
    "--remap-path-prefix=/cargo/a=dep",
    "--remap-path-prefix=/cargo/z=dep",
  ]);
  assert.equal(flags[4], `--remap-path-prefix=/rustc/${"a".repeat(40)}/library=rust`);
  assert.equal(
    flags.at(-1),
    "--remap-path-prefix=crates/sim/src/labs/path/../../../../content/src/path=content/path",
  );
  assert(!flags.includes("ignored"));
});
test("Plain flags follow Cargo whitespace splitting and missing compiler identity rejects", () => {
  assert.deepEqual(
    pathRustFlags({ version, registryDirs: [], plain: " --cfg custom  " }).slice(0, 2),
    ["--cfg", "custom"],
  );
  assert.throws(() => pathRustFlags({ version: "rustc unknown", registryDirs: [] }), /commit/);
});
