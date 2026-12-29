import { expect, test } from "@playwright/test";
import { reportStars } from "./support/c-board";
import { closeCoreReport, openCoreLevel, submitCoreLevel } from "./support/core-levels";
import { tailEstimates, tailLevel } from "./support/scale-tail";

test("Scale tail probability requires a number, grades all bands", async ({ page }) => {
  test.setTimeout(90_000);
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await openCoreLevel(page, tailLevel.id);
  const answerName = `Your estimate (${tailLevel.estimate.unit})`;
  const answer = page.getByRole("spinbutton", { name: answerName, exact: true });
  await answer.fill("");
  await expect(page.getByRole("button", { name: "Check answer", exact: true })).toBeDisabled();
  for (const [value, stars] of tailEstimates()) {
    await answer.fill(String(value));
    const report = await submitCoreLevel(page, stars > 0);
    await expect(reportStars(report, stars)).toBeVisible();
    await closeCoreReport(page);
  }
  await page.reload();
  await expect(answer).toHaveValue(String(tailLevel.estimate.answer));
  await submitCoreLevel(page, true);
  await page.close();
  expect(errors).toEqual([]);
});
