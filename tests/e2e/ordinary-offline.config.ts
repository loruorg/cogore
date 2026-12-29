import { defineConfig } from "@playwright/test";
import { resolveE2EOrigins } from "../../tools/e2e-origins.mjs";
import base from "./path-offline.config";

// The compiled Path registry binds this exact origin. Each test owns its listener.
process.env.TEST_OFFLINE_SITE_URL = resolveE2EOrigins(process.env).primary;
export default defineConfig({
  ...base,
  testMatch: "*.spec.ts",
  grep: /@fixed-origin/,
  grepInvert: [],
});
