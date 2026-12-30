// biome-ignore-all lint/suspicious/noUndeclaredEnvVars: This local test config has no Turbo cache.
import path from "node:path";
import { defineConfig, devices } from "@playwright/test";
import { resolveE2EOrigins } from "./tools/e2e-origins.mjs";

const origins = resolveE2EOrigins(process.env);
// Local iteration only: E2E_REUSE_SERVERS=1 lets one started front door and API serve
// several runs. The full runner always starts its own servers.
const reuse = process.env.E2E_REUSE_SERVERS === "1" && !process.env.CI;
const dist = path.resolve(
  process.env.WEB_DIST_PATH ?? process.env.COGORE_WEB_OUT_DIR ?? "apps/web/dist",
);

export default defineConfig({
  testDir: "./tests/e2e",
  testIgnore: [
    "**/work-queue-v2.spec.ts",
    "**/work-queue-v2-account.spec.ts",
    "**/work-queue-history.spec.ts",
  ],
  fullyParallel: true,
  forbidOnly: Boolean(process.env.CI),
  retries: process.env.CI ? 2 : 0,
  workers: process.env.CI ? 3 : 2,
  reporter: [["list"], ["html", { open: "never" }]],
  use: {
    baseURL: origins.primary,
    trace: process.env.CI ? "on-first-retry" : "retain-on-failure",
    screenshot: "only-on-failure",
  },
  projects: [
    { name: "mobile-chromium", use: { ...devices["Pixel 7"] } },
    {
      name: "mobile-webkit",
      // WebKit needs more time for repeated panel changes on a phone.
      timeout: 60_000,
      use: { ...devices["iPhone 15"], viewport: { width: 390, height: 844 } },
    },
    {
      name: "desktop-chromium",
      use: { ...devices["Desktop Chrome"], viewport: { width: 1440, height: 900 } },
    },
    {
      name: "desktop-firefox",
      use: { ...devices["Desktop Firefox"], viewport: { width: 1440, height: 900 } },
    },
  ],
  webServer: [
    {
      command: "node tests/e2e/support/share-frontdoor.mjs",
      env: {
        TEST_SHARE_PORT: new URL(origins.primary).port,
        TEST_SITE_URL: origins.primary,
        TEST_API_URL: origins.api,
        WEB_DIST_PATH: dist,
        TEST_SHARE_PROOF_PATH: path.resolve(".local/share-preview-proof"),
      },
      url: origins.primary,
      reuseExistingServer: reuse,
      timeout: 120_000,
    },
    {
      command: "node tests/e2e/support/start-backend.mjs",
      url: `${origins.api}/readyz`,
      reuseExistingServer: reuse,
      timeout: 240_000,
      env: {
        WEB_DIST_PATH: dist,
        TEST_SITE_URL: origins.primary,
        PUBLIC_CDN_URL: process.env.TEST_PUBLIC_CDN_URL ?? "http://localhost:59000/cogore-public",
        TEST_S3_ENDPOINT: process.env.TEST_S3_ENDPOINT ?? "http://127.0.0.1:59000",
        TEST_S3_ACCESS_KEY_ID: process.env.TEST_S3_ACCESS_KEY_ID ?? "cogore-local",
        TEST_S3_SECRET_ACCESS_KEY:
          process.env.TEST_S3_SECRET_ACCESS_KEY ?? "local-development-only",
      },
    },
  ],
});
