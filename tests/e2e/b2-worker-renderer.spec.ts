import { expect, type Page, test } from "@playwright/test";
import { addReplica, closeSettings } from "./support/a2-sandbox";
import { addBoardPart, boardParts } from "./support/boards";
import { FIRST_LEVEL } from "./support/first-level";
import { observeRenderer, rendererCommand } from "./support/renderer-worker";
import { webglRendererOnly } from "./support/webgl";

async function addPart(page: Page) {
  await addBoardPart(page, "API server");
  await boardParts(page, 1);
}
const board = (page: Page) => page.getByRole("application", { name: "System board", exact: true });

for (const theme of ["dark", "light"] as const) {
  test(`worker startup keeps edits and camera current in the ${theme} theme`, async ({
    page,
    browserName,
  }, info) => {
    webglRendererOnly(browserName);
    await page.emulateMedia({ colorScheme: theme, reducedMotion: "reduce" });
    let release!: () => void;
    const gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    await observeRenderer(page, () => gate);
    const errors: string[] = [];
    page.on("pageerror", (error) => errors.push(error.message));
    try {
      await page.goto("/sandbox", { waitUntil: "domcontentloaded" });
      await expect(board(page)).toHaveAttribute("data-renderer", "svg");
      await addPart(page);
      // One edit while the worker loads: the part size line shows two replicas ("× 2").
      await addReplica(page, "API server");
      await closeSettings(page);
      await board(page).dispatchEvent("wheel", {
        deltaX: 40,
        deltaY: 10,
        bubbles: true,
        cancelable: true,
      });
      await expect(board(page).locator("svg")).toContainText("× 2");
      expect(await page.evaluate(() => window.rendererProof.mainContexts)).toBe(0);
      await board(page).screenshot({ path: info.outputPath(`worker-setup-${theme}.png`) });
      // Read the first replacement at the DOM swap, before a later frame can conceal a blank image.
      await board(page).evaluate((element) => {
        const prior = element.querySelector("svg");
        if (!prior) throw new Error("The setup SVG is missing.");
        const svg = new XMLSerializer().serializeToString(prior);
        const observer = new MutationObserver(() => {
          const canvas = element.querySelector("canvas");
          if (!canvas) return;
          observer.disconnect();
          const copy = document.createElement("canvas");
          copy.width = canvas.width;
          copy.height = canvas.height;
          const context = copy.getContext("2d", { willReadFrequently: true });
          if (!context) throw new Error("The first image cannot be read.");
          context.drawImage(canvas, 0, 0);
          const state = window as typeof window & {
            firstWorkerImage?: {
              svg: string;
              png: string;
              width: number;
              height: number;
              opaque: number;
            };
          };
          const pixels = context.getImageData(0, 0, copy.width, copy.height).data;
          let opaque = 0;
          for (let at = 3; at < pixels.length; at += 4) if (pixels[at] === 255) opaque++;
          state.firstWorkerImage = {
            svg,
            png: copy.toDataURL(),
            width: copy.width,
            height: copy.height,
            opaque,
          };
        });
        observer.observe(element, { childList: true });
      });
      release();
      await expect(board(page)).toHaveAttribute("data-renderer-worker", "true");
      await expect(board(page).locator(":scope > canvas")).toHaveCount(1);
      await expect(board(page).locator(":scope > svg")).toHaveCount(0);
      const proof = await page.evaluate(async () => {
        const state = window as typeof window & {
          firstWorkerImage?: {
            svg: string;
            png: string;
            width: number;
            height: number;
            opaque: number;
          };
        };
        const image = state.firstWorkerImage;
        if (!image) throw new Error("The first image was not observed.");
        const canvas = document.createElement("canvas");
        canvas.width = image.width;
        canvas.height = image.height;
        const context = canvas.getContext("2d", { willReadFrequently: true });
        if (!context) throw new Error("The image comparison cannot run.");
        const read = async (url: string) => {
          const bitmap = new Image();
          await new Promise<void>((resolve, reject) => {
            bitmap.onload = () => resolve();
            bitmap.onerror = reject;
            bitmap.src = url;
          });
          context.clearRect(0, 0, canvas.width, canvas.height);
          context.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
          return context.getImageData(0, 0, canvas.width, canvas.height).data;
        };
        const svgUrl = URL.createObjectURL(new Blob([image.svg], { type: "image/svg+xml" }));
        const prior = await read(svgUrl),
          next = await read(image.png);
        URL.revokeObjectURL(svgUrl);
        let changed = 0;
        for (let at = 0; at < next.length; at += 4)
          if (
            Math.max(
              ...[0, 1, 2].map((channel) =>
                Math.abs((prior[at + channel] ?? 0) - (next[at + channel] ?? 0)),
              ),
            ) > 25
          )
            changed++;
        return {
          png: image.png,
          opaque: image.opaque,
          pixels: image.width * image.height,
          changed: changed / (image.width * image.height),
        };
      });
      expect(proof.opaque).toBe(proof.pixels);
      expect(proof.changed).toBeLessThan(0.02);
      const bounds = await page.evaluate(async () => {
        const state = window as typeof window & {
          firstWorkerImage?: { svg: string; png: string; width: number; height: number };
        };
        const first = state.firstWorkerImage;
        if (!first) throw new Error("The first worker image is missing.");
        const source = new DOMParser().parseFromString(first.svg, "image/svg+xml");
        // A part body is a rounded rect.
        const chip = source
          .querySelector("[data-node][fill]:not([fill='none'])")
          ?.getAttribute("fill");
        if (!chip || !/^#[0-9a-f]{6}$/i.test(chip)) throw new Error("The chip color is missing.");
        const rgb = [1, 3, 5].map((at) => Number.parseInt(chip.slice(at, at + 2), 16));
        const canvas = document.createElement("canvas");
        canvas.width = first.width;
        canvas.height = first.height;
        const context = canvas.getContext("2d", { willReadFrequently: true });
        if (!context) throw new Error("The image comparison cannot run.");
        const measure = async (url: string) => {
          const image = new Image();
          await new Promise<void>((resolve, reject) => {
            image.onload = () => resolve();
            image.onerror = reject;
            image.src = url;
          });
          context.clearRect(0, 0, canvas.width, canvas.height);
          context.drawImage(image, 0, 0, canvas.width, canvas.height);
          const pixels = context.getImageData(0, 0, canvas.width, canvas.height).data;
          const { width, height } = canvas;
          const chip = new Uint8Array(width * height);
          for (let at = 0; at < chip.length; at++)
            chip[at] = rgb.every((value, channel) => pixels[at * 4 + channel] === value) ? 1 : 0;
          // Only the solid body counts: a pixel with chip color in each pixel 2 px around it.
          // An edge of a thin line (the selection ring on the dark mask) can blend to the
          // dark chip color, and the two renderers smooth edges differently.
          const solid = (x: number, y: number) => {
            for (let dy = -2; dy <= 2; dy++)
              for (let dx = -2; dx <= 2; dx++) if (!chip[(y + dy) * width + x + dx]) return false;
            return true;
          };
          let left = width,
            top = height,
            right = -1,
            bottom = -1;
          for (let y = 2; y < height - 2; y++)
            for (let x = 2; x < width - 2; x++) {
              if (!chip[y * width + x] || !solid(x, y)) continue;
              left = Math.min(left, x);
              right = Math.max(right, x);
              top = Math.min(top, y);
              bottom = Math.max(bottom, y);
            }
          if (right < left) throw new Error("The chip body is missing from the image.");
          return [left, top, right, bottom];
        };
        const svgUrl = URL.createObjectURL(new Blob([first.svg], { type: "image/svg+xml" }));
        const before = await measure(svgUrl),
          after = await measure(first.png);
        URL.revokeObjectURL(svgUrl);
        return { before, after, ratio: Math.min(devicePixelRatio, 2) };
      });
      for (let edge = 0; edge < 4; edge++)
        expect(
          Math.abs((bounds.before[edge] ?? 0) - (bounds.after[edge] ?? 0)) / bounds.ratio,
        ).toBeLessThanOrEqual(1);
      await info.attach("first-worker-comparison", {
        body: JSON.stringify({
          changed: proof.changed,
          opaque: proof.opaque,
          pixels: proof.pixels,
          bounds,
        }),
        contentType: "application/json",
      });
      await info.attach("first-worker-image", {
        body: Buffer.from(proof.png.split(",")[1] ?? "", "base64"),
        contentType: "image/png",
      });
      await board(page).screenshot({ path: info.outputPath(`worker-ready-${theme}.png`) });
      expect(errors).toEqual([]);
    } finally {
      release();
    }
  });
}

test("worker context loss leaves one editable Canvas board", async ({ page, browserName }) => {
  webglRendererOnly(browserName);
  await observeRenderer(page);
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.goto("/sandbox");
  await expect(board(page)).toHaveAttribute("data-renderer-worker", "true");
  await addPart(page);
  await rendererCommand(page, "lose-context");
  await expect(board(page)).toHaveAttribute("data-renderer", "canvas");
  await expect(board(page).locator("canvas")).toHaveCount(1);
  expect(await page.evaluate(() => window.rendererProof.terminated)).toBe(1);
  await addReplica(page, "API server");
  await expect(page.getByRole("treeitem")).toContainText("API server, 2 replicas");
  await closeSettings(page);
  const before = await board(page).screenshot();
  await board(page).dispatchEvent("wheel", {
    deltaX: 100,
    deltaY: 10,
    bubbles: true,
    cancelable: true,
  });
  await expect.poll(async () => Buffer.compare(before, await board(page).screenshot())).not.toBe(0);
  expect(errors).toEqual([]);
});

test("worker load failure keeps the board editable", async ({ page }) => {
  await observeRenderer(page);
  await page.route("**/render-worker-*.js", (route) => route.abort());
  await page.goto("/sandbox");
  await expect(board(page)).toHaveAttribute("data-renderer", "canvas");
  await addPart(page);
  await expect(page.getByRole("treeitem")).toContainText("API server");
  await expect(board(page).locator("canvas")).toHaveCount(1);
  expect(await page.evaluate(() => window.rendererProof.terminated)).toBe(1);
});

test("a hidden live board stops worker frames and resumes the same worker", async ({
  page,
  browserName,
}) => {
  webglRendererOnly(browserName);
  await observeRenderer(page);
  // The first level runs a live check, so its board shows live traffic at once.
  await page.goto(FIRST_LEVEL);
  await expect(board(page)).toHaveAttribute("data-renderer-worker", "true");
  await expect
    .poll(() => page.evaluate(() => window.rendererProof.stats.trafficDraws))
    .toBeGreaterThan(2);
  await page.evaluate(() => {
    Object.defineProperty(document, "hidden", { configurable: true, value: true });
    document.dispatchEvent(new Event("visibilitychange"));
  });
  // A frame sent before the page hid can still finish on a slow device. Then nothing moves.
  // Each frame request gets one reply; on phones the first one can wait for a resize.
  await expect
    .poll(() =>
      page.evaluate(() => window.rendererProof.answered === window.rendererProof.requested),
    )
    .toBe(true);
  await page.waitForTimeout(200);
  const hidden = await page.evaluate(() => ({
    requested: window.rendererProof.requested,
    completed: window.rendererProof.completed,
    draws: window.rendererProof.stats.draws,
  }));
  await page.waitForTimeout(500);
  expect(
    await page.evaluate(() => ({
      requested: window.rendererProof.requested,
      completed: window.rendererProof.completed,
      draws: window.rendererProof.stats.draws,
    })),
  ).toEqual(hidden);
  await page.evaluate(() => {
    Object.defineProperty(document, "hidden", { configurable: true, value: false });
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await expect
    .poll(() => page.evaluate(() => window.rendererProof.completed))
    .toBeGreaterThan(hidden.completed + 2);
  expect(
    await page.evaluate(() => ({
      created: window.rendererProof.created,
      terminated: window.rendererProof.terminated,
    })),
  ).toEqual({ created: 1, terminated: 0 });
});

test("unmount during worker setup cancels the worker and its late replies", async ({ page }) => {
  let release!: () => void;
  const gate = new Promise<void>((resolve) => {
    release = resolve;
  });
  await observeRenderer(page, () => gate);
  try {
    await page.goto("/sandbox", { waitUntil: "domcontentloaded" });
    await expect
      .poll(() => page.evaluate(() => window.rendererProof.created), { timeout: 20_000 })
      .toBe(1);
    // A new board address closes the open board while its worker still loads.
    await page.evaluate(() => {
      location.hash = "#a2-board-not-on-this-device";
    });
    await expect.poll(() => page.evaluate(() => window.rendererProof.terminated)).toBe(1);
    release();
    await page.waitForTimeout(250);
    await expect(page.locator(".board-surface canvas, .board-surface svg")).toHaveCount(0);
    expect(await page.evaluate(() => window.rendererProof.completed)).toBe(0);
  } finally {
    release();
  }
});
