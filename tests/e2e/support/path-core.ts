import { readFileSync } from "node:fs";
import { expect, type Page } from "@playwright/test";
import { reportStars } from "./c-board";
import { closeCoreReport, openCoreLevel, submitCoreLevel } from "./core-levels";
import { fillNumber } from "./fields";

export type PathCoreLevel = "metal-01" | "fabric-03" | "light-01" | "light-02" | "light-07";
export function pathCoreFixture(id: PathCoreLevel, text = false) {
  const world = id.split("-")[0];
  return JSON.parse(
    readFileSync(
      new URL(
        `../../../packages/content/${text ? "text/en/" : ""}levels/${world}/${id}.json`,
        import.meta.url,
      ),
      "utf8",
    ),
  );
}
/**
 * Path levels grade a fixed design. The play page has the graded Run (or Check answer) and no
 * visual run, step or replay control.
 */
export async function openPathCore(page: Page, id: PathCoreLevel) {
  await openCoreLevel(page, id);
  await expect(page.locator(".play-run")).toBeVisible();
  for (const name of ["Pause", "Watch run", "Step", "Replay", "Watch live"]) {
    await expect(page.getByRole("button", { name, exact: true })).toBeHidden();
  }
}
/** The estimate field label. The page writes the unit "us" as µs. */
export const estimateLabel = (unit: string) => `Your estimate (${unit === "us" ? "µs" : unit})`;
export const pathWrongEstimate = { "metal-01": 1, "light-01": 5.876870775 } as const;
export async function setPathEstimate(page: Page, id: "metal-01" | "light-01", value: number | "") {
  const level = pathCoreFixture(id);
  const input = page.getByRole("spinbutton", {
    name: estimateLabel(level.estimate.unit),
    exact: true,
  });
  await fillNumber(input, String(value));
}
export async function setPathOrder(page: Page, steps: readonly string[]) {
  const words = pathCoreFixture("light-02", true);
  const section = page.getByRole("region", { name: "Order answer", exact: true });
  for (const [index, step] of steps.entries()) {
    const label = words.steps[step];
    const row = section
      .getByRole("listitem")
      .filter({ has: page.getByRole("button", { name: label, exact: true }) });
    while (
      (await row.evaluate((element) =>
        Array.from(element.parentElement?.children ?? []).indexOf(element),
      )) > index
    ) {
      await row.getByRole("button", { name: `Move ${label} up`, exact: true }).click();
    }
  }
  await expect(section.getByRole("listitem").locator(".order-label")).toHaveText(
    steps.map((step) => words.steps[step]),
  );
}
export async function checkPathResult(page: Page, pass: boolean, stars?: number) {
  const report = await submitCoreLevel(page, pass);
  if (stars !== undefined) await expect(reportStars(report, stars)).toBeVisible();
  await closeCoreReport(page);
}
/**
 * Phones keep the level settings (Path settings, Choices or Waves) in a sheet over the dock.
 * Open it with the dock button, as a player does. Wide screens show them in the side panel.
 */
export async function openLevelSettings(page: Page) {
  const wide = await page.evaluate(
    () => matchMedia("(min-width: 900px), (min-width: 560px) and (max-height: 540px)").matches,
  );
  if (wide) return;
  const button = page.locator(".play-dock .play-settings");
  // The button shows after hydration: the server page has the wide layout.
  await expect(button).toBeVisible({ timeout: 30_000 });
  if ((await button.getAttribute("aria-expanded")) !== "true") await button.click();
  await expect(button).toHaveAttribute("aria-expanded", "true");
}
export async function setPathTune(page: Page, distanceKm: number, factor: number) {
  await openLevelSettings(page);
  for (const [name, value] of [
    ["Distance (km)", distanceKm],
    ["Fiber route factor", factor],
  ] as const) {
    await fillNumber(page.getByRole("spinbutton", { name, exact: true }), String(value), true);
  }
}
