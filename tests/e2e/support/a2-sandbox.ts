import { expect, type Page } from "@playwright/test";
import { addBoardPart, boardParts, closePartsSheet, partsCatalog } from "./boards";

export const systemBoard = (page: Page) =>
  page.getByRole("application", { name: "System board", exact: true });

/** Open a new sandbox board and add one API server. The new part stays selected. */
export async function sandboxWithPart(page: Page) {
  await page.goto("/sandbox");
  const board = systemBoard(page);
  await expect(board).toBeVisible();
  await addBoardPart(page, "API server");
  await boardParts(page, 1);
  return board;
}

/** Show the settings of the selected part. Narrow screens open them from the selection bar. */
export async function partSettings(page: Page, name: string) {
  const settings = page.getByRole("region", { name: `${name} settings`, exact: true });
  if (!(await settings.isVisible())) {
    // The parts sheet covers the selection bar until it closes.
    await closePartsSheet(page);
    await page.getByRole("button", { name: "Settings", exact: true }).click();
  }
  await expect(settings).toBeVisible();
  return settings;
}

/** One edit on one part: one more replica changes its detail label on the board. */
export async function addReplica(page: Page, name: string) {
  const settings = await partSettings(page, name);
  const replicas = settings.getByRole("spinbutton", { name: "Replicas", exact: true });
  const before = Number(await replicas.inputValue());
  await settings.getByRole("button", { name: "Replicas +", exact: true }).click();
  await expect(replicas).toHaveValue(String(before + 1));
  return before + 1;
}

export async function closeSettings(page: Page) {
  await page.getByRole("button", { name: "Close settings", exact: true }).click();
}

/** Users send live traffic to one API server through one trace. */
export async function trafficBoard(page: Page) {
  await page.goto("/sandbox");
  const board = systemBoard(page);
  await expect(board).toBeVisible();
  await addBoardPart(page, "Users");
  // The new part stays selected, so the next part goes beside it and connects to it.
  const catalog = await partsCatalog(page);
  await catalog.getByRole("searchbox", { name: "Find a part" }).fill("API server");
  await catalog.getByRole("button", { name: "API server", exact: true }).click();
  await catalog.getByRole("searchbox", { name: "Find a part" }).fill("");
  await closePartsSheet(page);
  await boardParts(page, 2, 1);
  return board;
}

/** Set the request rate of the one traffic class in the sandbox test settings. */
export async function trafficRate(page: Page, rate: number) {
  await page.getByRole("button", { name: "Test settings", exact: true }).click();
  const panel = page.getByRole("complementary", { name: "Test settings" });
  await panel
    .getByRole("spinbutton", { name: "Requests per second", exact: true })
    .fill(String(rate));
  await panel.getByRole("button", { name: "Apply settings", exact: true }).click();
  await expect(panel).toHaveCount(0);
  await expect(page.getByRole("region", { name: "Simulation controls" })).toContainText(
    "Test settings saved.",
  );
}

/** Start the live test. The speed control shows only while the test runs. */
export async function watchLive(page: Page, speed?: string) {
  await page.getByRole("button", { name: "Watch live", exact: true }).click();
  const control = page.getByRole("combobox", { name: "Speed", exact: true });
  await expect(control).toBeVisible();
  if (speed) await control.selectOption(speed);
}

export async function pauseLive(page: Page) {
  await page.getByRole("button", { name: "Pause", exact: true }).click();
  await expect(page.getByRole("button", { name: "Watch live", exact: true })).toBeEnabled();
  // The speed control hides after a pause. On a phone the control bar then gets shorter
  // and the board grows, so wait until the board has its final size and buffer.
  await expect(page.getByRole("combobox", { name: "Speed", exact: true })).toHaveCount(0);
  await boardSettled(page);
}

/** Wait until the board keeps one size and its drawing buffer matches that size. */
export async function boardSettled(page: Page) {
  const board = systemBoard(page);
  let last = "";
  await expect
    .poll(
      async () => {
        const next = JSON.stringify(await board.boundingBox());
        const same = next === last;
        last = next;
        return same;
      },
      { intervals: [100] },
    )
    .toBe(true);
  await expect
    .poll(() =>
      board
        .locator("canvas")
        .evaluate(
          (canvas: HTMLCanvasElement) =>
            Math.abs(canvas.height / canvas.clientHeight - canvas.width / canvas.clientWidth) <
            0.01,
        ),
    )
    .toBe(true);
  await page.evaluate(async () => {
    for (let frame = 0; frame < 2; frame++)
      await new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
  });
}

/** Import a board file through the board file input. */
export async function importBoard(page: Page, file: unknown) {
  await page.getByLabel("Import board file", { exact: true }).setInputFiles({
    name: "board.cogore.json",
    mimeType: "application/json",
    buffer: Buffer.from(JSON.stringify(file)),
  });
}
