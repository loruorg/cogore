import path from "node:path";
import { fileURLToPath } from "node:url";

const clean = (id) => path.normalize(id.split("?")[0]);
const deferredSources = [
  "../apps/web/src/features/auth/AuthSheet.tsx",
  "../apps/web/src/state/outbox-upload.ts",
  "../apps/web/src/state/board-sync.ts",
].map((source) => fileURLToPath(new URL(source, import.meta.url)));

/**
 * Do not modulepreload deferred auth and service imports or their JS dependencies.
 * WebKit can retain a failed modulepreload across Reload (WebKit bug 270357).
 * Use the emitted source-to-chunk record; do not construct an asset URL.
 * Vite retains CSS dependencies outside resolveDependencies.
 */
export function authPreload(sources = deferredSources) {
  const targets = [...new Set((Array.isArray(sources) ? sources : [sources]).map(clean))];
  const emitted = new Set();
  return {
    name: "cogore-auth-import-preload",
    apply: "build",
    applyToEnvironment: (environment) => environment.name === "client",
    config(config) {
      const previous = config.build?.modulePreload;
      if (previous === false) return;
      const resolve = typeof previous === "object" ? previous.resolveDependencies : undefined;
      return {
        build: {
          modulePreload: {
            ...(typeof previous === "object" ? previous : {}),
            resolveDependencies(file, deps, context) {
              const result = resolve ? resolve(file, deps, context) : deps;
              return context.hostType === "js" && emitted.has(file) ? [] : result;
            },
          },
        },
      };
    },
    buildStart() {
      emitted.clear();
    },
    augmentChunkHash() {
      const config = this.environment.config;
      if (config.consumer !== "client" || config.isWorker) return;
      // Vite writes preload dependency arrays after the normal chunk hash.
      // Bind this policy to client URLs so immutable caches cannot keep an
      // earlier dependency list after a policy change.
      return JSON.stringify([
        "cogore-deferred-preload-v1",
        targets
          .map((target) => path.relative(config.root, target).replaceAll(path.sep, "/"))
          .sort(),
      ]);
    },
    generateBundle: {
      order: "pre",
      handler(_output, bundle) {
        // Astro shares the plugin across server and client environments. The
        // top-level SSR flag also applies to the later client build, so read
        // this output's consumer, not the root resolved configuration.
        if (this.environment.config.consumer !== "client" || this.environment.config.isWorker)
          return;
        for (const target of targets) {
          const entries = Object.values(bundle).filter(
            (entry) =>
              entry.type === "chunk" &&
              Object.keys(entry.modules).some((id) => clean(id) === target),
          );
          if (entries.length === 0) continue;
          if (entries.length !== 1)
            this.error(
              `Deferred preload: ${path.basename(target)} must have one emitted source chunk.`,
            );
          // A module used statically on another page can have isDynamicEntry=false.
          // Require its real emitted import edge instead of that chunk flag.
          if (
            !Object.values(bundle).some(
              (entry) =>
                entry.type === "chunk" && entry.dynamicImports.includes(entries[0].fileName),
            )
          )
            this.error(
              `Deferred preload: ${path.basename(target)} must have an emitted dynamic import.`,
            );
          emitted.add(entries[0].fileName);
        }
      },
    },
  };
}
