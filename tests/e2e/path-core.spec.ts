import { expect, test } from "@playwright/test";
import {
  checkPathResult,
  estimateLabel,
  openLevelSettings,
  openPathCore,
  pathCoreFixture,
  pathWrongEstimate,
  setPathEstimate,
  setPathOrder,
  setPathTune,
} from "./support/path-core";

for (const id of ["metal-01", "light-01"] as const) {
  test(`${id} requires an estimate, grades each band and keeps its answer after reload`, async ({
    page,
  }) => {
    test.setTimeout(120_000);
    const errors: string[] = [];
    page.on("pageerror", (error) => errors.push(error.message));
    const level = pathCoreFixture(id);
    await openPathCore(page, id);
    await setPathEstimate(page, id, "");
    await expect(page.getByRole("button", { name: "Check answer", exact: true })).toBeDisabled();
    for (const [value, stars] of [
      [pathWrongEstimate[id], 0],
      [level.estimate.answer * 0.6, 1],
      [level.estimate.answer * 0.8, 2],
      [level.estimate.answer * 0.95, 3],
      [level.estimate.answer, 3],
    ] as const) {
      await setPathEstimate(page, id, value);
      await checkPathResult(page, stars > 0, stars);
    }
    await page.reload();
    // The static field has the initial value until the simulator restores the answer.
    const estimate = page.getByRole("spinbutton", {
      name: estimateLabel(level.estimate.unit),
      exact: true,
    });
    await expect(estimate).toBeEnabled({ timeout: 30_000 });
    await expect(estimate).toHaveValue(String(level.estimate.answer));
    await checkPathResult(page, true, 3);
    await page.close();
    expect(errors).toEqual([]);
  });
}

test("Fabric simulates each selected design and preserves the correct choice after reload", async ({
  page,
}) => {
  test.setTimeout(120_000);
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  const words = pathCoreFixture("fabric-03", true);
  await openPathCore(page, "fabric-03");
  await expect(page.getByRole("button", { name: "Check answer", exact: true })).toBeDisabled();
  for (const option of ["pipeline", "offload", "tensor"]) {
    await page.getByRole("radio", { name: words.options[option], exact: true }).check();
    await checkPathResult(page, option === "tensor");
  }
  await page.reload();
  // The stored answer must select the same card and native control after a reload.
  const tensor = page.getByRole("radio", { name: words.options.tensor, exact: true });
  await expect(tensor).toBeEnabled({ timeout: 30_000 });
  const selected = page.locator('.pz-option[data-selected="true"]');
  await expect(selected.getByRole("radio")).toHaveValue("tensor");
  await expect(tensor).toBeChecked();
  await checkPathResult(page, true);
  await page.close();
  expect(errors).toEqual([]);
});

test("Light order rejects the initial answer and keeps the measured order after reload", async ({
  page,
}) => {
  test.setTimeout(120_000);
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  const level = pathCoreFixture("light-02");
  expect(level.orderPuzzle.steps).not.toEqual(level.orderPuzzle.solution);
  await openPathCore(page, "light-02");
  await checkPathResult(page, false, 0);
  await setPathOrder(page, [...level.orderPuzzle.solution].reverse());
  await checkPathResult(page, false, 0);
  await setPathOrder(page, level.orderPuzzle.solution);
  await checkPathResult(page, true, 3);
  await page.reload();
  await checkPathResult(page, true, 3);
  await page.close();
  expect(errors).toEqual([]);
});

test("Light distance and route factor grade both passing designs after reload", async ({
  page,
}) => {
  test.setTimeout(120_000);
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await openPathCore(page, "light-07");
  await setPathTune(page, 1000, 1);
  await checkPathResult(page, false);
  await setPathTune(page, 3000, 1);
  await checkPathResult(page, true);
  await setPathTune(page, 1500, 1.35);
  await checkPathResult(page, true);
  await page.reload();
  await openLevelSettings(page);
  await expect(page.getByRole("spinbutton", { name: "Distance (km)", exact: true })).toHaveValue(
    "1500",
  );
  await expect(
    page.getByRole("spinbutton", { name: "Fiber route factor", exact: true }),
  ).toHaveValue("1.35");
  await checkPathResult(page, true);
  await page.close();
  expect(errors).toEqual([]);
});
