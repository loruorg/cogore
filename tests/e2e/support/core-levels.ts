import { readFileSync } from "node:fs";
import { expect, type Page } from "@playwright/test";
import {
  boardIds,
  closeSettings,
  dragTrayPart,
  scoredRun,
  selectOnBoard,
  setSetting,
  settingField,
  traceControl,
} from "./c-board";

function fixture(name: string) {
  return JSON.parse(
    readFileSync(new URL(`../../../packages/content/${name}`, import.meta.url), "utf8"),
  );
}

export const shardLevel = fixture("levels/scale/scale-08.json");
export const shardWords = fixture("text/en/levels/scale/scale-08.json");
export const incidentLevel = fixture("levels/guard/guard-20.json");
export const incidentAlternative = fixture("levels/guard/guard-20.alt.json");
export const cacheLevel = fixture("levels/scale/scale-10.json");
export const cacheReference = fixture("levels/scale/scale-10.ref.json");

/** Select a part on the board. Its settings open in the side panel. */
export async function inspectCorePart(page: Page, id: string) {
  return selectOnBoard(page, { part: id });
}

/**
 * Add the fourth cache shard of the reference design: drag the tray tile to a free spot
 * after the last shard, set the reference size, connect it from the router, and set the
 * reference trace settings.
 */
export async function addCacheNode(page: Page) {
  const givenIds = new Set(cacheLevel.given.parts.map((part: { id: string }) => part.id));
  const givenLinks = new Set(cacheLevel.given.connections.map((link: { id: string }) => link.id));
  const added = cacheReference.parts.find((part: { id: string }) => !givenIds.has(part.id));
  expect(added.type).toBe("cache.redis");
  await closeSettings(page);
  await dragTrayPart(page, "Redis cache", ["cacheNode002", "cacheNode003"]);
  const tree = page.getByRole("tree", { name: "Board structure" });
  await expect(tree).toHaveAttribute("data-parts", String(givenIds.size + 1));
  await expect(tree).toHaveAttribute("data-connections", String(givenLinks.size));
  const id = (await boardIds(page)).parts.find((value) => !givenIds.has(value));
  if (!id) throw new Error("The new cache part is missing.");
  await selectOnBoard(page, { part: id });
  for (const name of ["vcpu", "ramGb", "sizeGb"]) await setSetting(page, name, added.props[name]);
  await closeSettings(page);
  const router = await selectOnBoard(page, { part: "cacheRoute01" });
  await router.getByRole("button", { name: "Redis cache", exact: true }).click();
  await expect(tree).toHaveAttribute("data-connections", String(givenLinks.size + 1));
  await closeSettings(page);
  const link = (await boardIds(page)).traces.find((value) => !givenLinks.has(value));
  if (!link) throw new Error("The new trace is missing.");
  await selectOnBoard(page, { trace: link });
  // A passing live check can open the report between two changes. On phones it then
  // hides the settings, so each change retries after the side panel is back.
  await expect(async () => {
    const protocol = await traceControl(page, "combobox", "Protocol");
    await protocol.selectOption("http2", { timeout: 2000 });
  }).toPass({ timeout: 30_000 });
  await expect(async () => {
    const automatic = await traceControl(page, "checkbox", "Automatic latency");
    await automatic.uncheck({ timeout: 2000 });
  }).toPass({ timeout: 30_000 });
  await setCoreNumber(page, "latency", 1);
  await closeSettings(page);
  return id;
}

export async function setCacheAlgorithm(page: Page, algorithm: string) {
  await inspectCorePart(page, "cacheRoute01");
  await (await settingField(page, "algorithm", "combobox")).selectOption(algorithm);
  await closeSettings(page);
}

export async function openCoreLevel(page: Page, id: string) {
  await page.goto(`/play/${id}`);
  await expect(page.getByRole("region", { name: "Play level", exact: true })).toBeVisible({
    timeout: 30_000,
  });
}

/** Set a number setting of the selected part or trace, by its catalog key. */
export async function setCoreNumber(page: Page, name: string, value: number) {
  await setSetting(page, name, value);
}

export async function inspectCoreTrace(page: Page, id: string) {
  return selectOnBoard(page, { trace: id });
}

export async function repairIncident(page: Page) {
  expect(incidentLevel.limits.maxEdits).toBe(3);
  for (const [id, name] of [
    ["incidentCall", "timeoutMs"],
    ["incidentReq1", "retries"],
  ] as const) {
    const trace = incidentAlternative.connections.find((item: { id: string }) => item.id === id);
    await inspectCoreTrace(page, id);
    await setSetting(page, name, trace[name]);
    await closeSettings(page);
  }
}

/** A scored run, like the old Submit button. Returns the report. */
export async function submitCoreLevel(page: Page, pass: boolean) {
  return scoredRun(page, pass);
}

export async function closeCoreReport(page: Page) {
  const report = page.locator(".play-report");
  await report.getByRole("button", { name: "Close report", exact: true }).click();
  await expect(report).toHaveCount(0);
}
