import { resolve } from "node:path";
import { defineConfig } from "@playwright/test";
import config from "../../playwright.config";

// These independent specs can share a server. The controller still runs account
// files separately so one account cannot exhaust the quota of another.
export const independent =
  /\/(?:(?:b2-(?!security\.)|b3-|figures-|read-|play-path-|play-report-|boss-stage-|challenge-stage-)[^/]*|play-layout|board|core-levels|home|hot-path|mobile-native|study|seo|site-shell)\.spec\.ts$/;
const servers = config.webServer;
if (!Array.isArray(servers)) throw new Error("Set the test servers in playwright.config.ts.");
export const base = {
  ...config,
  testDir: resolve("tests/e2e"),
  webServer: servers.map((server) => ({ ...server, cwd: process.cwd() })),
};
export default defineConfig({
  ...base,
  testIgnore: [config.testIgnore ?? []].flat().concat(independent),
});
