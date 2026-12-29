import { expect, test } from "@playwright/test";
import { addReplica, partSettings, sandboxWithPart, trafficBoard } from "./support/a2-sandbox";
import { clearBoardSelection } from "./support/boards";
import { observeRenderer, rendererCommand } from "./support/renderer-worker";
import { webglRendererFile } from "./support/webgl";

// Every case here checks the WebGL renderer (support/webgl.ts).
webglRendererFile();

declare global {
  interface Window {
    boardRenderProbe: { styles: number; uploads: number; draws: number; textures: number };
    boardGeometryProbe: { full: number; partial: number };
  }
}

test("a new label on one part updates its GPU rows without replacing the scene texture", async ({
  page,
}) => {
  await observeRenderer(page);
  const board = await sandboxWithPart(page);
  await expect(board).toHaveAttribute("data-renderer", "webgl");
  await partSettings(page, "API server");
  await rendererCommand(page, "reset");
  // The replica count is the detail label of the part on the board.
  await addReplica(page, "API server");
  await expect(page.getByRole("treeitem")).toContainText("API server, 2 replicas");
  await expect
    .poll(() => page.evaluate(() => window.rendererProof.stats.partialScene))
    .toBeGreaterThan(0);
  expect(await page.evaluate(() => window.rendererProof.stats.fullScene)).toBe(0);
});

test("camera pan reuses GPU geometry and cached theme colors", async ({ page }) => {
  await observeRenderer(page);
  await page.addInitScript(() => {
    window.boardRenderProbe = { styles: 0, uploads: 0, draws: 0, textures: 0 };
    const computed = window.getComputedStyle;
    window.getComputedStyle = (element, pseudo) => {
      if (element.matches(".board-surface")) window.boardRenderProbe.styles++;
      return computed.call(window, element, pseudo);
    };
  });
  // A sandbox board with no live test: only the camera moves.
  const board = await trafficBoard(page);
  await clearBoardSelection(page);
  await expect(board).toHaveAttribute("data-renderer", "webgl");
  await expect(page.getByTitle("select to enable accessibility for this content")).toHaveCount(0);
  // Let the initial worker routes and font textures settle before measuring camera work.
  await page.waitForTimeout(500);
  const before = await board.screenshot();
  await rendererCommand(page, "reset");
  const stats = await board.evaluate(async (element) => {
    window.boardRenderProbe.styles = 0;
    for (let frame = 0; frame < 12; frame++) {
      const draws = window.rendererProof.stats.draws;
      element.dispatchEvent(
        new WheelEvent("wheel", { deltaX: 8, deltaY: 1, bubbles: true, cancelable: true }),
      );
      for (let wait = 0; wait < 30 && window.rendererProof.stats.draws === draws; wait++)
        await new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
      if (window.rendererProof.stats.draws === draws)
        throw new Error("The pan did not draw a frame.");
    }
    return { ...window.rendererProof.stats, styles: window.boardRenderProbe.styles };
  });
  expect(stats.styles).toBe(0);
  expect(stats.uploads).toBe(0);
  expect(stats.textures).toBe(0);
  expect(stats.draws).toBeGreaterThanOrEqual(12);
  expect(Buffer.compare(before, await board.screenshot())).not.toBe(0);
});

test("the retained board redraws after a theme change and a buffer resize", async ({ page }) => {
  await page.emulateMedia({ colorScheme: "dark" });
  await page.goto("/play/signal-01");
  const board = page.getByRole("application", { name: "System board", exact: true });
  await expect(board).toHaveAttribute("data-renderer", "webgl");
  await expect(page.locator("html")).toHaveAttribute("data-theme", "oxblood");
  const dark = await board.screenshot();
  await page.emulateMedia({ colorScheme: "light" });
  await expect(page.locator("html")).toHaveAttribute("data-theme", "white-mask");
  expect(Buffer.compare(dark, await board.screenshot())).not.toBe(0);
  await page.setViewportSize({ width: 700, height: 900 });
  const canvas = board.locator("canvas");
  await expect
    .poll(() =>
      canvas.evaluate((element: HTMLCanvasElement) =>
        Math.abs(element.width - element.clientWidth * Math.min(devicePixelRatio, 2)),
      ),
    )
    .toBeLessThanOrEqual(1);
  const bytes = [...(await board.screenshot())];
  const pixels = await page.evaluate(async (bytes) => {
    const bitmap = await createImageBitmap(
      new Blob([new Uint8Array(bytes)], { type: "image/png" }),
    );
    const canvas = document.createElement("canvas");
    canvas.width = bitmap.width;
    canvas.height = bitmap.height;
    const context = canvas.getContext("2d");
    if (!context) throw new Error("Canvas is not available.");
    context.drawImage(bitmap, 0, 0);
    bitmap.close();
    const pixels = context.getImageData(0, 0, canvas.width, canvas.height).data;
    let light = 0;
    let chip = 0;
    for (let at = 0; at < pixels.length; at += 4) {
      if ((pixels[at] ?? 0) > 200) light++;
      if ((pixels[at] ?? 0) < 80) chip++;
    }
    return { light: light / (pixels.length / 4), chip: chip / (pixels.length / 4) };
  }, bytes);
  expect(pixels.light).toBeGreaterThan(0.6);
  expect(pixels.chip).toBeGreaterThan(0.01);
});
