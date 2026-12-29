import { expect, type Page, test } from "@playwright/test";
import { openBoardFile } from "./support/a2-board-file";
import { sandboxWithPart, trafficBoard } from "./support/a2-sandbox";
import { clearBoardSelection } from "./support/boards";
import { installRenderProbe, renderProbeCommand } from "./support/renderer-probe";
import { webglRendererFile } from "./support/webgl";

// Every case here checks the WebGL renderer (support/webgl.ts).
webglRendererFile();

declare global {
  interface Window {
    resizeProbe: {
      block: boolean;
      fail: boolean;
      waits: number;
      writes: number;
      draws: number;
      blockingTimeouts: number[];
      emptyTasks: number;
      geometryUploads: number;
    };
  }
}

async function probe(page: Page) {
  await installRenderProbe(page, "resizeProbe", (channel) => {
    const state = {
      block: false,
      fail: false,
      waits: 0,
      writes: 0,
      draws: 0,
      blockingTimeouts: [] as number[],
      emptyTasks: 0,
      geometryUploads: 0,
    };
    channel.publish(state);
    const report = () => channel.publish({ ...state });
    channel.command((value) => {
      Object.assign(state, value);
      report();
    });
    const contexts = new WeakSet<HTMLCanvasElement | OffscreenCanvas>();
    const measured = (canvas: HTMLCanvasElement | OffscreenCanvas) => contexts.has(canvas);
    const gl = WebGL2RenderingContext.prototype;
    for (const method of ["texImage2D", "texSubImage2D"] as const) {
      const original = gl[method];
      Reflect.set(gl, method, function (this: WebGL2RenderingContext, ...args: unknown[]) {
        if (measured(this.canvas) && this.getParameter(this.ACTIVE_TEXTURE) === this.TEXTURE1)
          state.geometryUploads++;
        report();
        return Reflect.apply(original, this, args);
      });
    }
    const wait = gl.clientWaitSync,
      draw = gl.drawArraysInstanced;
    gl.clientWaitSync = function (sync, flags, timeout) {
      if (measured(this.canvas)) {
        state.waits++;
        if (timeout) state.blockingTimeouts.push(timeout);
        report();
        if (state.block) return state.fail ? this.WAIT_FAILED : this.TIMEOUT_EXPIRED;
      }
      return wait.call(this, sync, flags, timeout);
    };
    gl.drawArraysInstanced = function (...args) {
      if (measured(this.canvas)) state.draws++;
      draw.apply(this, args);
      report();
    };
    const surfaces = [];
    if (typeof HTMLCanvasElement !== "undefined") surfaces.push(HTMLCanvasElement.prototype);
    if (typeof OffscreenCanvas !== "undefined") surfaces.push(OffscreenCanvas.prototype);
    for (const surface of surfaces) {
      const get = surface.getContext;
      Object.defineProperty(surface, "getContext", {
        configurable: true,
        writable: true,
        value(this: HTMLCanvasElement | OffscreenCanvas, kind: string, ...args: unknown[]) {
          const value = Reflect.apply(get, this, [kind, ...args]);
          if (kind === "webgl2" && value) contexts.add(this);
          return value;
        },
      });
      for (const key of ["width", "height"]) {
        const descriptor = Object.getOwnPropertyDescriptor(surface, key);
        if (!descriptor?.set) throw new Error("The canvas dimension setter is missing.");
        const set = descriptor.set;
        Object.defineProperty(surface, key, {
          ...descriptor,
          set(this: HTMLCanvasElement | OffscreenCanvas, value: number) {
            const track = measured(this);
            const before = state.draws;
            set.call(this, value);
            if (track) {
              state.writes++;
              queueMicrotask(() => {
                if (state.draws === before) state.emptyTasks++;
                report();
              });
            }
          },
        });
      }
    }
  });
}

/** The board file menu still opens and closes while the GPU waits. */
async function useBoardFileMenu(page: Page) {
  const menu = await openBoardFile(page);
  await expect(menu.getByRole("textbox", { name: "Board title" })).toBeVisible();
  await menu.locator("summary").click();
  await expect(menu.getByRole("textbox", { name: "Board title" })).toBeHidden();
}

/** The level controls beside the board still open and close while the GPU waits. */
async function usePageControls(page: Page) {
  await page.getByRole("button", { name: "Hint", exact: true }).click();
  await expect(page.getByRole("complementary", { name: "Hint" })).toBeVisible();
  await page.getByRole("button", { name: "Close hint", exact: true }).click();
  await expect(page.getByRole("complementary", { name: "Hint" })).toHaveCount(0);
}

test("a busy GPU preserves the old image and controls until the latest resize is ready", async ({
  page,
}) => {
  await probe(page);
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.emulateMedia({ colorScheme: "light", reducedMotion: "reduce" });
  // A sandbox board with no live test is idle once the resize is drawn.
  const board = await trafficBoard(page);
  await clearBoardSelection(page);
  await expect(board).toHaveAttribute("data-renderer", "webgl");
  const canvas = board.locator("canvas");
  const original = await canvas.evaluate((canvas: HTMLCanvasElement) => {
    return { width: canvas.width, height: canvas.height };
  });
  await renderProbeCommand(page, "resizeProbe", {
    block: true,
    waits: 0,
    writes: 0,
    emptyTasks: 0,
  });
  await page.setViewportSize({ width: 700, height: 940 });
  await expect.poll(() => page.evaluate(() => window.resizeProbe.waits)).toBeGreaterThanOrEqual(3);
  expect(
    await canvas.evaluate((canvas: HTMLCanvasElement) => ({
      width: canvas.width,
      height: canvas.height,
    })),
  ).toEqual(original);
  expect(await page.evaluate(() => window.resizeProbe.writes)).toBe(0);
  await useBoardFileMenu(page);
  await page.setViewportSize({ width: 760, height: 900 });
  expect(await page.evaluate(() => window.resizeProbe.writes)).toBe(0);
  const screenshot = [...(await board.screenshot())];
  const image = await page.evaluate(async (bytes) => {
    const bitmap = await createImageBitmap(
      new Blob([new Uint8Array(bytes)], { type: "image/png" }),
    );
    const canvas = document.createElement("canvas");
    canvas.width = bitmap.width;
    canvas.height = bitmap.height;
    const ctx = canvas.getContext("2d");
    if (!ctx) throw new Error("The image canvas is missing.");
    ctx.drawImage(bitmap, 0, 0);
    bitmap.close();
    const pixels = ctx.getImageData(0, 0, canvas.width, canvas.height).data;
    let light = 0,
      dark = 0;
    for (let i = 0; i < pixels.length; i += 4) {
      if ((pixels[i] ?? 0) > 200) light++;
      if ((pixels[i] ?? 0) < 80) dark++;
    }
    return { light: light / (pixels.length / 4), dark: dark / (pixels.length / 4) };
  }, screenshot);
  expect(image.light).toBeGreaterThan(0.6);
  // Day parts are white with thin dark outlines and text: the drawn board has about 0.4
  // percent dark pixels. Without the board image, the board controls leave about 0.1 percent.
  expect(image.dark).toBeGreaterThan(0.002);
  await renderProbeCommand(page, "resizeProbe", { block: false });
  await expect
    .poll(() =>
      canvas.evaluate((canvas: HTMLCanvasElement) =>
        Math.max(
          Math.abs(canvas.width - canvas.clientWidth * Math.min(devicePixelRatio, 2)),
          Math.abs(canvas.height - canvas.clientHeight * Math.min(devicePixelRatio, 2)),
        ),
      ),
    )
    .toBeLessThanOrEqual(1);
  const result = await page.evaluate(async () => {
    // A completed worker resize can still have one coalesced frame in flight.
    let prior = window.resizeProbe.draws,
      still = 0;
    const start = performance.now();
    while (still < 4) {
      await new Promise(requestAnimationFrame);
      still = window.resizeProbe.draws === prior ? still + 1 : 0;
      prior = window.resizeProbe.draws;
      if (performance.now() - start > 2000)
        throw new Error("The resized board did not become idle.");
    }
    return window.resizeProbe;
  });
  expect(result.writes).toBeGreaterThan(0);
  expect(result.emptyTasks).toBe(0);
  expect(result.blockingTimeouts).toEqual([]);
  const draws = result.draws;
  await page.evaluate(async () => {
    for (let i = 0; i < 12; i++) await new Promise(requestAnimationFrame);
  });
  expect(await page.evaluate(() => window.resizeProbe.draws)).toBe(draws);
  expect(errors).toEqual([]);
});

test("a failed resize fence recovers through Canvas and keeps board controls usable", async ({
  page,
}) => {
  await probe(page);
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.goto("/play/signal-01");
  const board = page.getByRole("application", { name: "System board", exact: true });
  await expect(board).toHaveAttribute("data-renderer", "webgl");
  await renderProbeCommand(page, "resizeProbe", { block: true, fail: true });
  await page.setViewportSize({ width: 700, height: 940 });
  await expect(board).toHaveAttribute("data-renderer", "canvas");
  await expect(page.getByRole("treeitem")).toHaveCount(4);
  await usePageControls(page);
  const before = await board.screenshot();
  await board.dispatchEvent("wheel", { deltaX: 100, deltaY: 10, bubbles: true, cancelable: true });
  await expect.poll(async () => Buffer.compare(before, await board.screenshot())).not.toBe(0);
  expect(errors).toEqual([]);
});

test("two board edits during a GPU wait update the retained scene when the resize ends", async ({
  page,
}) => {
  await probe(page);
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.emulateMedia({ reducedMotion: "no-preference" });
  const board = await sandboxWithPart(page);
  await expect(board).toHaveAttribute("data-renderer", "webgl");
  await board.focus();
  // Setup can upload geometry for some time (fit and label steps). Block only an idle board,
  // so each upload that this test counts comes from the edits during the wait.
  await expect
    .poll(async () => {
      const uploads = await page.evaluate(() => window.resizeProbe.geometryUploads);
      await page.waitForTimeout(500);
      return (await page.evaluate(() => window.resizeProbe.geometryUploads)) === uploads;
    })
    .toBe(true);
  await renderProbeCommand(page, "resizeProbe", { block: true, geometryUploads: 0 });
  await page.setViewportSize({ width: 710, height: 920 });
  await expect.poll(() => page.evaluate(() => window.resizeProbe.waits)).toBeGreaterThan(2);
  const modifier = await page.evaluate(() =>
    /Mac|iPhone|iPad/.test(navigator.platform) ? "Meta" : "Control",
  );
  for (let i = 0; i < 2; i++) {
    await board.press(`${modifier}+ArrowRight`);
    await page.evaluate(async () => {
      for (let frame = 0; frame < 3; frame++) await new Promise(requestAnimationFrame);
    });
  }
  expect(await page.evaluate(() => window.resizeProbe.geometryUploads)).toBe(0);
  await renderProbeCommand(page, "resizeProbe", { block: false });
  await expect
    .poll(() => page.evaluate(() => window.resizeProbe.geometryUploads))
    .toBeGreaterThan(0);
  expect(errors).toEqual([]);
});
