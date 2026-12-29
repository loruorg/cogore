import { expect, test } from "@playwright/test";
import { closeSettings, settingField } from "./support/c-board";
import {
  addCacheNode,
  cacheLevel,
  closeCoreReport,
  incidentLevel,
  inspectCorePart,
  openCoreLevel,
  repairIncident,
  setCacheAlgorithm,
  setCoreNumber,
  shardLevel,
  shardWords,
  submitCoreLevel,
} from "./support/core-levels";

test("adding one cache node passes with stable hashing and fails with modulo hashing", async ({
  page,
}) => {
  test.setTimeout(90_000);
  await openCoreLevel(page, cacheLevel.id);
  await submitCoreLevel(page, false);
  await closeCoreReport(page);
  await addCacheNode(page);
  await submitCoreLevel(page, true);
  await closeCoreReport(page);
  await setCacheAlgorithm(page, "modulo_hash");
  await submitCoreLevel(page, false);
  await closeCoreReport(page);
  await setCacheAlgorithm(page, "consistent_hash");
  await page.reload();
  await submitCoreLevel(page, true);
});

test("the shard key simulates all three choices and keeps the successful answer", async ({
  page,
}) => {
  await openCoreLevel(page, shardLevel.id);
  expect(shardLevel.choose.options).toEqual(["user", "time", "hash"]);
  for (const option of shardLevel.choose.options as string[]) {
    await page.getByRole("radio", { name: shardWords.options[option], exact: true }).check();
    await submitCoreLevel(page, option === "hash");
    await closeCoreReport(page);
  }
  await page.reload();
  await expect(
    page.getByRole("radio", { name: shardWords.options.hash, exact: true }),
  ).toBeChecked();
  await submitCoreLevel(page, true);
});

test("the incident passes in two edits and rejects a fourth edit", async ({ page }) => {
  test.setTimeout(60_000);
  await openCoreLevel(page, incidentLevel.id);
  await submitCoreLevel(page, false);
  await closeCoreReport(page);
  await repairIncident(page);
  await submitCoreLevel(page, true);
  await closeCoreReport(page);
  await inspectCorePart(page, "incidentApi1");
  await (await settingField(page, "circuitBreaker", "checkbox")).check();
  await closeSettings(page);
  await submitCoreLevel(page, true);
  await closeCoreReport(page);
  await inspectCorePart(page, "incidentApi1");
  await setCoreNumber(page, "workerPool", 33);
  await closeSettings(page);
  const report = await submitCoreLevel(page, false);
  await expect(
    report.locator(".report-targets li").filter({ hasText: "Too many edits" }),
  ).toContainText(/4\s*at most 3/);
});
