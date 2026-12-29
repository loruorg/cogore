import { spawnSync } from "node:child_process";
import { buildEndToEnd } from "../../tools/e2e-build.mjs";

// The shared pack already contains the simulator and the training model.
// Keep the account site and the historical queue fixtures in their own build.
await buildEndToEnd({
  run(command, args, options) {
    if (command === "pnpm" && args.length === 1 && args[0] === "build") {
      args = [
        "--filter",
        "@cogore/web",
        "build",
        "--config",
        "../../.github/scripts/astro.config.mjs",
      ];
    }
    const result = spawnSync(command, args, { ...options, stdio: "inherit" });
    if (result.error) throw result.error;
    return result.status ?? 1;
  },
});
