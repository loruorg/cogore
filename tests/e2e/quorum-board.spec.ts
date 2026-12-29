import { expect, test } from "@playwright/test";
import { reportStars } from "./support/c-board";
import { importQuorumDesign } from "./support/c-quorum";
import { closeCoreReport, openCoreLevel, submitCoreLevel } from "./support/core-levels";

for (const id of ["quorum-04", "quorum-28"] as const) {
  test(`${id} grades peer links, shows RTO seconds`, async ({ page }) => {
    test.setTimeout(120_000);
    const errors: string[] = [];
    page.on("pageerror", (error) => errors.push(error.message));
    await openCoreLevel(page, id);
    // The goals list the level limits before the first test.
    await expect(
      page.locator(".goals li").filter({ hasText: "Recovery time (RTO)" }),
    ).toContainText("under 0.6 s");
    await submitCoreLevel(page, false);
    await closeCoreReport(page);
    for (const [choice, pass] of [
      ["ref", true],
      ["naive", false],
      ["alt", true],
      ["ref", true],
    ] as const) {
      await importQuorumDesign(page, id, choice);
      const report = await submitCoreLevel(page, pass);
      if (choice === "ref") {
        await expect(reportStars(report, 3)).toBeVisible();
        const rto = report.locator(".report-targets li").filter({ hasText: "Recovery time (RTO)" });
        await expect(rto).toContainText("0.6 s");
        await expect(rto).not.toContainText("ms");
      }
      await closeCoreReport(page);
    }
    await page.reload();
    await expect(page.getByRole("region", { name: "Play level", exact: true })).toBeVisible();
    await submitCoreLevel(page, true);
    await page.close();
    expect(errors).toEqual([]);
  });
}
