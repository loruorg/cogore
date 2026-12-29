import { defineConfig, devices } from "@playwright/test";

/**
 * Release smoke tests: the static site as a guest sees it, with no API service.
 * Run after `pnpm build`: `pnpm test:smoke`.
 */
const port = Number(process.env.SMOKE_PORT ?? 4500);
export default defineConfig({
  testDir: "./tests/smoke",
  fullyParallel: true,
  forbidOnly: Boolean(process.env.CI),
  retries: process.env.CI ? 1 : 0,
  reporter: [["list"]],
  use: { baseURL: `http://127.0.0.1:${port}`, trace: "retain-on-failure" },
  projects: [
    { name: "phone", use: { ...devices["Pixel 7"] } },
    {
      name: "desktop",
      use: { ...devices["Desktop Chrome"], viewport: { width: 1440, height: 900 } },
    },
  ],
  webServer: {
    command: "node tests/smoke/serve.mjs",
    env: { SMOKE_PORT: String(port) },
    url: `http://127.0.0.1:${port}/`,
    reuseExistingServer: !process.env.CI,
    timeout: 120_000,
  },
});
