import { execFileSync } from "node:child_process";
import { readFile } from "node:fs/promises";

const data = JSON.parse(execFileSync("pnpm", ["licenses", "list", "--json"], { encoding: "utf8" }));
const allowed = new Set([
  "MIT",
  "Apache-2.0",
  "BSD-2-Clause",
  "BSD-3-Clause",
  "ISC",
  "0BSD",
  "Zlib",
  "CC0-1.0",
  "OFL-1.1",
  "Unicode-3.0",
  "CC-BY-4.0",
  "BlueOak-1.0.0",
  "Python-2.0",
]);
const permitted = (license) =>
  typeof license === "string" &&
  license.split(/\s+(?:OR|AND)\s+/).every((part) => allowed.has(part.replace(/[()]/g, "")));
// Build and test tools. None may enter a shipped bundle.
const buildOnly = new Set([
  "@axe-core/playwright",
  "axe-core",
  "lightningcss",
  ...[
    "darwin-arm64",
    "darwin-x64",
    "linux-x64-gnu",
    "linux-x64-musl",
    "linux-arm64-gnu",
    "linux-arm64-musl",
    "linux-arm-gnueabihf",
    "win32-x64-msvc",
    "win32-arm64-msvc",
    "freebsd-x64",
    "android-arm64",
  ].map((platform) => `lightningcss-${platform}`),
]);
const failures = [];
for (const [license, packages] of Object.entries(data)) {
  if (permitted(license)) continue;
  for (const item of packages) {
    if (license === "MPL-2.0" && buildOnly.has(item.name)) continue;
    failures.push(`${item.name}: ${license}`);
  }
}
const bundle = JSON.parse(await readFile(".local/bundle-licenses.json", "utf8"));
if (bundle.audited !== true || !Array.isArray(bundle.packages))
  throw new Error("Run the audited web build first.");
for (const item of bundle.packages)
  if (!permitted(item.license)) failures.push(`Bundled dependency ${item.name}: ${item.license}`);
if (failures.length) {
  console.error(`License check failed:\n${failures.join("\n")}`);
  process.exitCode = 1;
} else
  console.log(
    `Dependency licenses passed. ${bundle.packages.length} bundled packages checked; required MPL tools stay outside the bundle.`,
  );
