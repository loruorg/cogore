import { createHash } from "node:crypto";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

export const labsRoot = fileURLToPath(new URL("../", import.meta.url));
export const root = resolve(labsRoot, "../../../../..");
export const imageIds = readdirSync(labsRoot)
  .filter((id) => existsSync(resolve(labsRoot, id, "still.ts")))
  .sort();
export const styles = (id: string) => [
  resolve(root, "packages/ui/src/tokens.css"),
  ...["kit/diagram.css", "kit/gauge.css", "labs.css", `${id}/style.css`].map((path) =>
    resolve(labsRoot, path),
  ),
];

/** Include the drawings, their models and all shared style imports. Live controls do not affect a still. */
export function inputs(id: string) {
  const hash = createHash("sha256");
  const seen = new Set<string>();
  function include(path: string) {
    if (seen.has(path)) return;
    seen.add(path);
    const source = readFileSync(path);
    hash.update(source);
    if (!path.endsWith(".ts") && !path.endsWith(".css")) return;
    for (const [, name] of source
      .toString()
      .matchAll(/(?:from |import |@import )["'](\.[^"']+)["']/g)) {
      if (name)
        include(
          resolve(
            dirname(path),
            name.endsWith(".css") || name.endsWith(".ts") ? name : `${name}.ts`,
          ),
        );
    }
  }
  for (const path of styles(id)) include(path);
  for (const path of ["still.ts", "meta.ts"]) include(resolve(labsRoot, id, path));
  for (const path of [
    "tools/lab-images.mjs",
    "tools/mark-assets.mjs",
    "packages/ui/src/mark.ts",
    "packages/ui/fonts/geist/geist-latin.woff2",
  ])
    include(resolve(root, path));
  return hash.digest("hex");
}
