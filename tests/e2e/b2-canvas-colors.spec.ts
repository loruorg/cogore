import { expect, test } from "@playwright/test";
import { houseThemes } from "../../packages/ui/src/themes";
import { firstLevelRects, fittedCamera, zoomLevel } from "./support/a1-play";
import { FIRST_LEVEL, solveFirstLevel } from "./support/first-level";
import { installRenderProbe } from "./support/renderer-probe";
import { webglRendererOnly } from "./support/webgl";

declare global {
  interface Window {
    canvasColorRead(x: number, y: number, w?: number, h?: number): number[];
    trafficColors: Record<string, number[]>;
  }
}

test("Canvas keeps the house chip color on a hot part without renderer color readback", async ({
  page,
}, info) => {
  await page.addInitScript(() => {
    Object.defineProperty(HTMLCanvasElement.prototype, "transferControlToOffscreen", {
      value: undefined,
    });
    const context = HTMLCanvasElement.prototype.getContext;
    const read = CanvasRenderingContext2D.prototype.getImageData;
    HTMLCanvasElement.prototype.getContext = function (
      this: HTMLCanvasElement,
      kind: string,
      ...args: unknown[]
    ) {
      if (String(kind).startsWith("webgl")) return null;
      return Reflect.apply(context, this, [kind, ...args]);
    } as typeof context;
    // Only this test helper may read pixels. Production rendering must not do so.
    window.canvasColorRead = (x, y, w, h) => {
      const canvas = document.querySelector<HTMLCanvasElement>(".board-surface canvas");
      const ctx = canvas?.getContext("2d");
      if (!canvas || !ctx) throw new Error("The Canvas board is missing.");
      const scale = canvas.width / canvas.getBoundingClientRect().width;
      return Array.from(
        read.call(
          ctx,
          Math.round(x * scale),
          Math.round(y * scale),
          w === undefined ? 1 : Math.max(1, Math.round(w * scale)),
          h === undefined ? 1 : Math.max(1, Math.round(h * scale)),
        ).data,
      );
    };
    CanvasRenderingContext2D.prototype.getImageData = () => {
      throw new Error("Production color readback is forbidden.");
    };
  });
  await page.emulateMedia({ reducedMotion: "reduce" });
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.goto(FIRST_LEVEL);
  const board = page.getByRole("application", { name: "System board", exact: true });
  await expect(board).toHaveAttribute("data-renderer", "canvas");
  // The live check overloads the database before the player adds a cache.
  await expect(page.locator(".goals li", { hasText: "Error rate" })).toHaveAttribute(
    "data-state",
    "fail",
    { timeout: 15_000 },
  );
  const rects = await firstLevelRects(page);
  const body = rects.db;
  if (!body) throw new Error("The database part is missing.");
  const view = async () => {
    // Fit is instant with reduced motion. It gives the camera that the test computes.
    // The play bar has the Fit button (.play-zoom). Phones hide that group and a phone
    // report sheet covers the board, so the click goes to the button directly.
    await page
      .locator('.play-zoom button[aria-label="Fit"], .board-zoom button[aria-label="Fit"]')
      .first()
      .dispatchEvent("click");
    const camera = await fittedCamera(page, Object.values(rects));
    await expect(zoomLevel(page)).toHaveText(`${Math.round(camera.zoom * 100)}%`);
    return {
      camera,
      x: camera.x + (body.x + body.w - 20) * camera.zoom,
      y: camera.y + (body.y + 16) * camera.zoom,
    };
  };
  const { camera, x, y } = await view();
  const bytes = (hex: string) => [1, 3, 5].map((at) => Number.parseInt(hex.slice(at, at + 2), 16));
  for (const theme of houseThemes) {
    await page.emulateMedia({ colorScheme: theme.appearance });
    await expect(page.locator("html")).toHaveAttribute("data-theme", theme.id);
    // Heat never fills the body: a hot part keeps its chip color, so its text
    // stays readable, and shows heat with a --hot outline and halo.
    const expected = bytes(theme.colors.chip);
    await expect
      .poll(() => page.evaluate(({ x, y }) => window.canvasColorRead(x, y), { x, y }))
      .toEqual([...expected, 255]);
    // The title keeps the chip ink on a hot part in both themes.
    const ink = bytes(theme.colors["chip-ink"]);
    const pixels = await page.evaluate(
      ({ body, camera }) =>
        window.canvasColorRead(
          camera.x + (body.x + 16) * camera.zoom,
          camera.y + (body.y + 22) * camera.zoom,
          (body.w - 32) * camera.zoom,
          22 * camera.zoom,
        ),
      { body, camera },
    );
    let inkPixels = 0;
    for (let at = 0; at < pixels.length; at += 4)
      if (ink.every((channel, i) => pixels[at + i] === channel) && pixels[at + 3] === 255)
        inkPixels++;
    expect(inkPixels).toBeGreaterThan(0);
    await page.screenshot({ path: info.outputPath(`canvas-hot-${theme.id}.png`) });
  }
  await solveFirstLevel(page);
  // The report can take room from the board, so the camera is measured again.
  const cooled = await view();
  for (const theme of houseThemes) {
    await page.emulateMedia({ colorScheme: theme.appearance });
    await expect
      .poll(() => page.evaluate(({ x, y }) => window.canvasColorRead(x, y), cooled))
      .toEqual([...bytes(theme.colors.chip), 255]);
  }
  expect(errors).toEqual([]);
});

test("WebGL traffic uses exact house color uniforms without canvas readback", async ({
  page,
  browserName,
}) => {
  webglRendererOnly(browserName);
  await installRenderProbe(page, "trafficColors", (channel) => {
    const colors: Record<string, number[]> = {};
    channel.publish(colors);
    const noRead = () => {
      throw new Error("Production color readback is forbidden.");
    };
    if (typeof CanvasRenderingContext2D !== "undefined")
      CanvasRenderingContext2D.prototype.getImageData = noRead;
    if (typeof OffscreenCanvasRenderingContext2D !== "undefined")
      OffscreenCanvasRenderingContext2D.prototype.getImageData = noRead;
    const names = new WeakMap<WebGLUniformLocation, string>();
    const location = WebGL2RenderingContext.prototype.getUniformLocation;
    WebGL2RenderingContext.prototype.getUniformLocation = function (program, name) {
      const found = location.call(this, program, name);
      if (found) names.set(found, name);
      return found;
    };
    const uniform = WebGL2RenderingContext.prototype.uniform3f;
    WebGL2RenderingContext.prototype.uniform3f = function (at, r, g, b) {
      const name = at && names.get(at);
      if (name?.endsWith("Color")) {
        colors[name] = [r, g, b];
        channel.publish({ ...colors });
      }
      uniform.call(this, at, r, g, b);
    };
  });
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.goto(FIRST_LEVEL);
  const board = page.getByRole("application", { name: "System board", exact: true });
  // The setup SVG shows until the render worker draws its first image.
  await expect(board).toHaveAttribute("data-renderer", "webgl", { timeout: 15_000 });
  // A build level runs live traffic after its first check, with no run button.
  await expect(board).toHaveAttribute("data-traffic", "running", { timeout: 15_000 });
  await expect.poll(() => board.getAttribute("data-stream-count").then(Number)).toBeGreaterThan(0);
  for (const theme of houseThemes) {
    await page.emulateMedia({ colorScheme: theme.appearance });
    await expect(page.locator("html")).toHaveAttribute("data-theme", theme.id);
    const expected = Object.fromEntries(
      [
        // Requests are --signal; errors and drops are --hot; retries are --warn.
        ["signalColor", theme.colors.signal],
        ["failColor", theme.colors.hot],
        ["retryColor", theme.colors.warn],
      ].map(([key, css]) => [
        key,
        [1, 3, 5].map((at) => Number.parseInt((css ?? "").slice(at, at + 2), 16) / 255),
      ]),
    );
    await expect.poll(() => page.evaluate(() => window.trafficColors)).toMatchObject(expected);
  }
  expect(errors).toEqual([]);
});
