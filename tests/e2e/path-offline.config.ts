import path from "node:path";
import { defineConfig } from "@playwright/test";
import base from "../../playwright.config";
import { resolveE2EOrigins } from "../../tools/e2e-origins.mjs";

const site = resolveE2EOrigins(process.env).primary;
delete process.env.TEST_PATH_PACK_ORIGIN;
const servers = base.webServer;
if (!Array.isArray(servers) || !servers[1])
  throw new Error("The fixed API test server is missing.");
const backend = servers[1];
if (!base.projects) throw new Error("The fixed browser profiles are missing.");
export default defineConfig({
  ...base,
  testDir: path.resolve("tests/e2e"),
  testMatch: "path-core-offline.spec.ts",
  fullyParallel: false,
  workers: 1,
  retries: 0,
  use: { ...base.use, baseURL: site },
  projects: base.projects.map((project) => ({
    ...project,
    use: {
      ...project.use,
      viewport: project.name?.startsWith("mobile-")
        ? { width: 390, height: 844 }
        : { width: 1440, height: 900 },
    },
  })),
  // Each serial test owns and stops the exact site origin. The API stays local.
  webServer: [
    {
      ...backend,
      cwd: process.cwd(),
      env: {
        ...backend.env,
        TEST_SITE_URL: site,
        PUBLIC_CDN_URL:
          process.env.TEST_PUBLIC_CDN_URL ??
          backend.env?.PUBLIC_CDN_URL ??
          "http://localhost:59000/cogore-public",
      },
    },
  ],
});
