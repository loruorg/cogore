// biome-ignore-all lint/suspicious/noUndeclaredEnvVars: This local test config has no Turbo cache.
import { defineConfig } from "@playwright/test";
import { resolveE2EOrigins } from "../../tools/e2e-origins.mjs";
import base from "./path-offline.config";

const origins = resolveE2EOrigins(process.env);
const site = origins.secondary;
process.env.TEST_PATH_PACK_ORIGIN = origins.primary;
if (!Array.isArray(base.webServer) || !base.webServer[0])
  throw new Error("The fixed Path API server is missing.");
const backend = base.webServer[0];
export default defineConfig({
  ...base,
  use: { ...base.use, baseURL: site },
  webServer: [{ ...backend, env: { ...backend.env, TEST_SITE_URL: site } }],
});
