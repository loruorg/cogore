import { buildEndToEnd } from "../../tools/e2e-build.mjs";

await buildEndToEnd({
  buildFromPacks: [
    "--filter",
    "@cogore/web",
    "build",
    "--config",
    "../../.github/scripts/astro.config.mjs",
  ],
});
