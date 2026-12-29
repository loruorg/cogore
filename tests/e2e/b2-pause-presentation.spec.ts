import { expect, type Locator, test } from "@playwright/test";
import { installRenderProbe } from "./support/renderer-probe";
import { webglRendererFile } from "./support/webgl";

// Every case here checks the WebGL renderer (support/webgl.ts).
webglRendererFile();

/**
 * Run changes its fill and shadow in 200 ms when it becomes enabled after a pause. The board
 * screenshots include the dock, so wait until that change ends.
 */
function transitionsDone(control: Locator) {
  return control.evaluate((element) =>
    Promise.all(element.getAnimations().map((animation) => animation.finished.catch(() => {}))),
  );
}

declare global {
  interface Window {
    pausePresentation: { hold: boolean; waiting: number; release(): void };
    pauseDraws: { draws: number };
  }
}
// A survive level has a "Run" button and no live check that restarts traffic.
const SURVIVE_LEVEL = "/play/signal-20";

test("Pause keeps Run disabled until the final worker image is presented", async ({ page }) => {
  await page.addInitScript(() => {
    const waiting: { worker: Worker; data: unknown }[] = [];
    window.pausePresentation = {
      hold: false,
      waiting: 0,
      release() {
        this.hold = false;
        for (const item of waiting)
          item.worker.dispatchEvent(new MessageEvent("message", { data: item.data }));
        waiting.length = 0;
      },
    };
    const NativeWorker = window.Worker;
    window.Worker = class extends NativeWorker {
      constructor(url: string | URL, options?: WorkerOptions) {
        super(url, options);
        if (!String(url).includes("render-worker-")) return;
        this.addEventListener("message", (event) => {
          if (event.data?.type === "frame" && window.pausePresentation.hold) {
            waiting.push({ worker: this, data: event.data });
            window.pausePresentation.waiting++;
            event.stopImmediatePropagation();
          }
        });
      }
    };
  });
  await installRenderProbe(page, "pauseDraws", (channel) => {
    const stats = { draws: 0 };
    channel.publish(stats);
    const draw = WebGL2RenderingContext.prototype.drawArraysInstanced;
    WebGL2RenderingContext.prototype.drawArraysInstanced = function (...args) {
      stats.draws++;
      draw.apply(this, args);
      channel.publish({ ...stats });
    };
  });
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.goto(SURVIVE_LEVEL);
  const board = page.getByRole("application", { name: "System board", exact: true });
  await expect(board).toHaveAttribute("data-renderer-worker", "true", { timeout: 15_000 });
  const run = page.getByRole("button", { name: "Run", exact: true });
  await expect(run).toBeEnabled();
  // K on the board starts a visual run. K again pauses it.
  await board.focus();
  await page.keyboard.press("k");
  await expect(board).toHaveAttribute("data-traffic", "running");
  await expect.poll(() => board.getAttribute("data-pulse-count").then(Number)).toBeGreaterThan(0);
  await page.evaluate(() => {
    window.pausePresentation.hold = true;
  });
  await expect.poll(() => page.evaluate(() => window.pausePresentation.waiting)).toBeGreaterThan(0);
  await page.keyboard.press("k");
  await expect(run).toBeDisabled();
  // A scored run from the keyboard waits for the same image.
  await page.keyboard.press("Control+Enter");
  await page.waitForTimeout(150);
  await expect(run).toBeDisabled();
  await expect(page.locator(".play-report")).toHaveCount(0);
  await page.evaluate(() => window.pausePresentation.release());
  await expect(run).toBeEnabled();
  await expect(board).toHaveAttribute("data-traffic", "paused");
  await transitionsDone(run);
  const before = await board.screenshot(),
    draws = await page.evaluate(() => window.pauseDraws.draws);
  await page.waitForTimeout(250);
  expect(Buffer.compare(before, await board.screenshot())).toBe(0);
  expect(await page.evaluate(() => window.pauseDraws.draws)).toBe(draws);
  expect(errors).toEqual([]);
});
