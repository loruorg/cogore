import { createHash } from "node:crypto";
import { mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { brotliCompress, constants, gzip } from "node:zlib";

const repository = fileURLToPath(new URL("../", import.meta.url));
const compress = { gzip: promisify(gzip), brotli: promisify(brotliCompress) };
async function measure(file) {
  const bytes = await readFile(file);
  const [gzipped, brotlied] = await Promise.all([
    compress.gzip(bytes, { level: 9 }),
    compress.brotli(bytes, { params: { [constants.BROTLI_PARAM_QUALITY]: 11 } }),
  ]);
  return {
    sha256: createHash("sha256").update(bytes).digest("hex"),
    raw: bytes.length,
    gzip: gzipped.length,
    brotli: brotlied.length,
  };
}
/** Measures files in the thread pool of zlib. The result keeps the order of `names`. */
export async function measureAll(folder, names, atOnce = 16) {
  const results = new Array(names.length);
  const work = names.entries();
  await Promise.all(
    Array.from({ length: atOnce }, async () => {
      for (const [index, name] of work)
        results[index] = { name, ...(await measure(path.join(folder, name))) };
    }),
  );
  return results;
}
function emittedPath(name) {
  if (
    !name ||
    name.startsWith("/") ||
    /[?#\\]/.test(name) ||
    name.split("/").some((part) => !part || part === "." || part === "..")
  )
    throw new Error(`Bundle size: invalid emitted path ${name}.`);
  return name;
}
async function htmlFiles(dir, prefix = "") {
  const result = [];
  for (const entry of await readdir(path.join(dir, prefix), { withFileTypes: true })) {
    const name = path.posix.join(prefix, entry.name);
    if (entry.isDirectory()) result.push(...(await htmlFiles(dir, name)));
    else if (entry.isFile() && name.endsWith(".html")) result.push(name);
  }
  return result.sort();
}

/** Exact local build evidence. Runtime coverage and budget enforcement are separate. */
export function bundleSizes({
  projectRoot = repository,
  recordFile = path.join(projectRoot, ".local/bundle-sizes.json"),
} = {}) {
  recordFile = path.resolve(recordFile);
  if (!recordFile.startsWith(path.resolve(projectRoot, ".local") + path.sep))
    throw new Error("Bundle size: build records must stay in the local task folder.");
  const sources = new Map();
  const assets = new Set();
  let base = "/";
  const sourceName = (id) =>
    id.startsWith("\0")
      ? id
      : path.relative(projectRoot, id.split("?")[0]).replaceAll(path.sep, "/");
  const collect = (scope) => ({
    name: `cogore-bundle-size-${scope}`,
    apply: "build",
    generateBundle: {
      order: "post",
      handler(_output, bundle) {
        const server = scope === "client" && this.environment.config.consumer !== "client";
        for (const item of Object.values(bundle)) {
          // Astro emits page styles in its server build. These are public
          // assets; server JavaScript and its private source graph are not.
          if (server && (item.type !== "asset" || !item.fileName.endsWith(".css"))) continue;
          emittedPath(item.fileName);
          assets.add(item.fileName);
          if (item.type !== "chunk") continue;
          const record = {
            scope,
            entry: Boolean(item.isEntry),
            dynamicEntry: Boolean(item.isDynamicEntry),
            facade: item.facadeModuleId ? sourceName(item.facadeModuleId) : null,
            modules: Object.keys(item.modules).map(sourceName).sort(),
            imports: [...item.imports].sort(),
            dynamicImports: [...item.dynamicImports].sort(),
            css: [...(item.viteMetadata?.importedCss ?? [])].sort(),
            assets: [
              ...new Set([
                ...(item.referencedFiles ?? []),
                ...(item.viteMetadata?.importedAssets ?? []),
              ]),
            ].sort(),
          };
          const previous = sources.get(item.fileName);
          if (previous && JSON.stringify(previous) !== JSON.stringify(record))
            throw new Error(`Bundle size: conflicting source records for ${item.fileName}.`);
          sources.set(item.fileName, record);
        }
      },
    },
  });
  return {
    name: "cogore-bundle-sizes",
    hooks: {
      "astro:config:setup": ({ command, config, updateConfig }) => {
        if (command !== "build") return;
        base = config.base ?? "/";
        const previous = config.vite.worker?.plugins;
        updateConfig({
          vite: {
            plugins: [collect("client")],
            worker: { plugins: () => [...(previous?.() ?? []), collect("worker")] },
          },
        });
      },
      "astro:build:generated": async ({ dir, logger }) => {
        const output = fileURLToPath(dir);
        if (recordFile.startsWith(path.resolve(output) + path.sep))
          throw new Error("Bundle size: build records must stay outside the public output.");
        const files = (await measureAll(output, [...assets].sort())).map((file) => ({
          ...file,
          source: sources.get(file.name) ?? null,
        }));
        const pages = await measureAll(output, await htmlFiles(output));
        if (!pages.length || !files.some((file) => file.source?.scope === "client"))
          throw new Error("Bundle size: the static pages or client source graph are missing.");
        // Write outside dist. Internal source paths must not enter the public pack.
        await mkdir(path.dirname(recordFile), { recursive: true });
        await writeFile(
          recordFile,
          `${JSON.stringify(
            {
              version: 1,
              scope:
                "Emitted client and worker assets and Astro page styles, before service-worker generation.",
              budgetsVerified: false,
              base,
              files,
              pages,
            },
            null,
            2,
          )}\n`,
        );
        logger.info(`Recorded local sizes and source modules for ${files.length} assets.`);
      },
    },
  };
}
