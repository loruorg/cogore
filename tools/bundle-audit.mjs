import { mkdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
export function bundleAudit() {
  const packages = new Map();
  return {
    name: "cogore-bundle-license-audit",
    async generateBundle(_options, bundle) {
      for (const chunk of Object.values(bundle)) {
        if (chunk.type !== "chunk") continue;
        for (const id of Object.keys(chunk.modules)) {
          if (!id.includes("node_modules/") || id.startsWith("\0")) continue;
          let dir = path.dirname(id.split("?")[0]);
          while (dir.includes("node_modules")) {
            try {
              const meta = JSON.parse(await readFile(path.join(dir, "package.json"), "utf8"));
              if (meta.name && meta.version) {
                packages.set(`${meta.name}@${meta.version}`, {
                  name: meta.name,
                  version: meta.version,
                  license: meta.license ?? "UNKNOWN",
                });
                break;
              }
            } catch (error) {
              if (error.code !== "ENOENT" && error.code !== "ENOTDIR") throw error;
            }
            const parent = path.dirname(dir);
            if (parent === dir) break;
            dir = parent;
          }
        }
      }
      await mkdir(path.join(root, ".local"), { recursive: true });
      await writeFile(
        path.join(root, ".local/bundle-licenses.json"),
        `${JSON.stringify(
          {
            audited: true,
            packages: [...packages.values()].sort((a, b) => a.name.localeCompare(b.name)),
          },
          null,
          2,
        )}\n`,
      );
    },
  };
}
