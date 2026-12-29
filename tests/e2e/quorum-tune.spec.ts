import { readFileSync } from "node:fs";
import { expect, type Page, test } from "@playwright/test";
import { propertyName } from "../../apps/web/src/lib/property-labels";
import { cachedTuneBypass } from "../../packages/board/src/model/tune-controls.fixture";
import type { BoardSnapshot } from "../../packages/schema/src/index";
import {
  closeSettings,
  playAction,
  reportStars,
  scoredRun,
  selectOnBoard,
  setSetting,
  settingField,
} from "./support/c-board";

const level = JSON.parse(
  readFileSync(
    new URL("../../packages/content/levels/quorum/quorum-08.json", import.meta.url),
    "utf8",
  ),
) as { given: BoardSnapshot; id: string; seed: string };

async function openLevel(page: Page) {
  await page.goto("/play/quorum-08");
  await expect(page.getByRole("region", { name: "Play level", exact: true })).toBeVisible({
    timeout: 30_000,
  });
}
const inspectDatabase = (page: Page) => selectOnBoard(page, { part: "db" });
const closeReport = (page: Page) =>
  page.getByRole("button", { name: "Close report", exact: true }).click();

test("Quorum Tune exposes only authored controls and keeps the safe design on reload", async ({
  page,
}) => {
  test.setTimeout(60_000);
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await openLevel(page);
  await scoredRun(page, false);
  await closeReport(page);
  await inspectDatabase(page);
  await expect(await settingField(page, "readQuorum")).toBeEnabled();
  await expect(await settingField(page, "writeQuorum")).toBeEnabled();
  // A Tune inspector shows only the authored knobs; fixed part settings stay hidden.
  const inspector = page.locator("section.inspector");
  for (const name of ["replicas", "vcpu", "ramGb", "replicaLagS", "readYourWrites", "replication"])
    await expect(inspector.getByLabel(propertyName(name), { exact: true })).toHaveCount(0);
  await setSetting(page, "readQuorum", 3);
  await closeSettings(page);
  const report = await scoredRun(page, true);
  await expect(reportStars(report, 3)).toBeVisible();
  await page.reload();
  await expect(page.getByRole("region", { name: "Play level", exact: true })).toBeVisible();
  await inspectDatabase(page);
  await expect(await settingField(page, "readQuorum")).toHaveValue("3");
  await setSetting(page, "readQuorum", 2);
  await setSetting(page, "writeQuorum", 2);
  await closeSettings(page);
  await scoredRun(page, true);
  await closeReport(page);
  const trace = await selectOnBoard(page, { trace: "requests" });
  for (const name of ["timeoutMs", "retries", "baseMs", "maxMs", "maxConnections"])
    await expect(await settingField(page, name)).toBeDisabled();
  await expect(trace.getByRole("combobox", { name: "Protocol", exact: true })).toBeDisabled();
  await expect(trace.getByRole("checkbox", { name: "Cut trace", exact: true })).toBeDisabled();
  expect(errors).toEqual([]);
});

test("Quorum Tune rejects a cached replica bypass and reset restores the authored policy", async ({
  page,
}) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  const bytes = cachedTuneBypass(level.given, level.id, level.seed);
  // Phones held upright keep build and tune boards under their own turned key.
  const size = page.viewportSize();
  const portrait = Boolean(size && size.width <= 639 && size.height > size.width);
  const name = `cogore:board:level:quorum-08${portrait ? ":portrait" : ""}`;
  await page.goto("/map");
  await page.evaluate(
    async ({ bytes, name }) => {
      const db = await new Promise<IDBDatabase>((resolve, reject) => {
        const request = indexedDB.open(name);
        request.onupgradeneeded = () => {
          request.result.createObjectStore("updates", { autoIncrement: true });
          request.result.createObjectStore("custom");
        };
        request.onsuccess = () => resolve(request.result);
        request.onerror = () => reject(request.error);
      });
      await new Promise<void>((resolve, reject) => {
        const tx = db.transaction("updates", "readwrite");
        tx.objectStore("updates").add(new Uint8Array(bytes));
        tx.oncomplete = () => resolve();
        tx.onabort = () => reject(tx.error);
      });
      db.close();
    },
    { bytes, name },
  );
  await openLevel(page);
  await expect(page.locator(".play-status")).toContainText("Fixed level settings changed");
  const report = await scoredRun(page, false);
  await expect(report).toContainText("Fixed level settings changed");
  await closeReport(page);
  // Phones keep "Start over" in the More actions menu.
  await playAction(page, "Start over");
  await inspectDatabase(page);
  // Start over restores the authored policy: replicas are fixed again, so no knob shows them.
  await expect(
    page.locator("section.inspector").getByLabel(propertyName("replicas"), { exact: true }),
  ).toHaveCount(0);
  await expect(await settingField(page, "readQuorum")).toBeEnabled();
  await setSetting(page, "readQuorum", 3);
  await closeSettings(page);
  await scoredRun(page, true);
  expect(errors).toEqual([]);
});
