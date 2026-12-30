import { expect, type Locator, test } from "@playwright/test";
import { installRenderProbe, renderProbeCommand } from "./support/renderer-probe";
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
    qualityProbe: {
      slow: boolean;
      instances: number;
      streams: number;
      draws: number;
      errors: number[];
    };
  }
}

// The governor measures draw cost: the input thread work for a frame plus the GPU draw.
// "main" draws WebGL on the page thread. "worker" draws it in the render worker.
for (const load of ["main", "worker"] as const)
  test(`sustained slow ${load} frames reduce pulse detail and DPR while pause keeps its final image`, async ({
    page,
  }) => {
    // Four quality steps need at least 8 s of slow frames.
    test.setTimeout(60_000);
    if (load === "main")
      await page.addInitScript(() => {
        Object.defineProperty(HTMLCanvasElement.prototype, "transferControlToOffscreen", {
          value: undefined,
        });
      });
    await installRenderProbe(page, "qualityProbe", (channel) => {
      const stats = { slow: false, instances: 0, streams: 0, draws: 0, errors: [] as number[] };
      channel.publish(stats);
      channel.command((value) => {
        stats.slow = Boolean(value);
        channel.publish({ ...stats });
      });
      // Clear runs once per frame, even when fewer pulses are visible at lower quality.
      const clear = WebGL2RenderingContext.prototype.clear;
      WebGL2RenderingContext.prototype.clear = function (mask) {
        if (stats.slow) {
          const end = performance.now() + 45;
          while (performance.now() < end) {
            /* Controlled renderer work. */
          }
        }
        clear.call(this, mask);
      };
      const draw = WebGL2RenderingContext.prototype.drawArraysInstanced;
      WebGL2RenderingContext.prototype.drawArraysInstanced = function (...args) {
        const program = this.getParameter(this.CURRENT_PROGRAM) as WebGLProgram | null;
        if (program && this.getUniformLocation(program, "clock")) {
          stats.instances = args[3];
          stats.draws++;
        }
        if (program && this.getUniformLocation(program, "flowClock")) stats.streams = args[3];
        draw.apply(this, args);
        const error = this.getError();
        if (error) stats.errors.push(error);
        channel.publish({ ...stats });
      };
    });
    const errors: string[] = [];
    page.on("pageerror", (error) => errors.push(error.message));
    // A survive level has a "Run" button and no live check that restarts traffic.
    await page.goto("/play/signal-20");
    const board = page.getByRole("application", { name: "System board", exact: true });
    await expect(board).toHaveAttribute("data-renderer", "webgl", { timeout: 15_000 });
    const run = page.getByRole("button", { name: "Run", exact: true });
    await expect(run).toBeEnabled();
    if (load === "worker") await expect(board).toHaveAttribute("data-renderer-worker", "true");
    else await expect(board).not.toHaveAttribute("data-renderer-worker", "true");
    await renderProbeCommand(page, "qualityProbe", true);
    // K on the board starts a visual run. K again pauses it.
    await board.focus();
    await page.keyboard.press("k");
    await expect(board).toHaveAttribute("data-traffic", "running");
    await expect
      .poll(async () => Number(await board.getAttribute("data-quality")), { timeout: 30_000 })
      .toBeGreaterThanOrEqual(4);
    await expect
      .poll(() =>
        board
          .locator("canvas")
          .evaluate((canvas: HTMLCanvasElement) => Math.abs(canvas.width - canvas.clientWidth)),
      )
      .toBeLessThanOrEqual(1);
    const state = await board.evaluate((element) => {
      const canvas = element.querySelector("canvas");
      if (!canvas) throw new Error("The board canvas is absent.");
      return {
        width: canvas.width,
        cssWidth: canvas.clientWidth,
        marks: Number((element as HTMLElement).dataset.pulseCount),
        ...window.qualityProbe,
      };
    });
    expect(Math.abs(state.width - state.cssWidth)).toBeLessThanOrEqual(1);
    expect(state.instances).toBeLessThanOrEqual(
      Math.floor(state.marks / 4) * 2 + Math.min(state.marks % 4, 2),
    );
    expect(state.instances + state.streams).toBeGreaterThan(0);
    expect(state.errors).toEqual([]);
    await renderProbeCommand(page, "qualityProbe", false);
    await board.focus();
    await page.keyboard.press("k");
    await expect(run).toBeEnabled();
    await expect(board).toHaveAttribute("data-traffic", "paused");
    await transitionsDone(run);
    const before = await board.screenshot();
    const draws = await page.evaluate(() => window.qualityProbe.draws);
    await page.waitForTimeout(250);
    expect(Buffer.compare(before, await board.screenshot())).toBe(0);
    expect(await page.evaluate(() => window.qualityProbe.draws)).toBe(draws);
    expect(errors).toEqual([]);
  });
