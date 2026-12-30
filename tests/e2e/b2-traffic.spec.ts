import { expect, type Page, test } from "@playwright/test";
import { pauseLive, trafficBoard, trafficRate, watchLive } from "./support/a2-sandbox";
import { clearBoardSelection } from "./support/boards";
import { installRenderProbe, renderProbeCommand } from "./support/renderer-probe";
import { webglRendererOnly } from "./support/webgl";

declare global {
  interface Window {
    trafficProbe: {
      draws: number;
      instances: number;
      streamDraws: number;
      streamInstances: number;
      streamUploads: number;
      hideStreams: boolean;
      checkMarks: boolean;
      denseMarks: number;
      errors: number[];
      frames: Record<number, number>;
      text: string[];
      tick: number;
    };
  }
}
async function probe(page: Page, canvas = false) {
  if (canvas)
    await page.addInitScript(() => {
      Object.defineProperty(HTMLCanvasElement.prototype, "transferControlToOffscreen", {
        value: undefined,
      });
      const get = HTMLCanvasElement.prototype.getContext;
      HTMLCanvasElement.prototype.getContext = function (
        this: HTMLCanvasElement,
        name: string,
        ...args: unknown[]
      ) {
        if (name.startsWith("webgl")) return null;
        return Reflect.apply(get, this, [name, ...args]);
      } as typeof get;
    });
  await installRenderProbe(page, "trafficProbe", (channel) => {
    const state = {
      draws: 0,
      instances: 0,
      streamDraws: 0,
      streamInstances: 0,
      streamUploads: 0,
      hideStreams: false,
      checkMarks: false,
      denseMarks: 0,
      errors: [] as number[],
      frames: {} as Record<number, number>,
      text: [] as string[],
      tick: 0,
    };
    channel.publish(state);
    let queued = false;
    const report = () => {
      if (queued) return;
      queued = true;
      queueMicrotask(() => {
        queued = false;
        channel.publish({ ...state });
      });
    };
    channel.command((value) => {
      Object.assign(state, value);
      channel.publish({ ...state });
    });
    const gl = WebGL2RenderingContext.prototype;
    const clear = gl.clear;
    gl.clear = function (mask) {
      if (mask & this.COLOR_BUFFER_BIT) {
        // A frame starts. A frame with no visible mark or stream issues no draw for it.
        state.tick++;
        state.instances = 0;
        state.streamInstances = 0;
        state.denseMarks = 0;
        // Publish after the frame's draw calls, also when the frame draws nothing.
        report();
      }
      clear.call(this, mask);
    };
    const streamBuffers = new WeakSet<WebGLBuffer>();
    const attribute = gl.vertexAttribPointer;
    gl.vertexAttribPointer = function (...args) {
      if (args[0] === 0 && args[1] === 2 && args[4] === 8) {
        const buffer = this.getParameter(this.ARRAY_BUFFER_BINDING) as WebGLBuffer | null;
        if (buffer) streamBuffers.add(buffer);
      }
      attribute.apply(this, args);
    };
    for (const name of ["bufferData", "bufferSubData"] as const) {
      const original = gl[name];
      Reflect.set(gl, name, function (this: WebGL2RenderingContext, ...args: unknown[]) {
        if (
          args[0] === this.ARRAY_BUFFER &&
          streamBuffers.has(this.getParameter(this.ARRAY_BUFFER_BINDING))
        )
          state.streamUploads++;
        return Reflect.apply(original, this, args);
      });
    }
    const draw = WebGL2RenderingContext.prototype.drawArraysInstanced;
    WebGL2RenderingContext.prototype.drawArraysInstanced = function (...args) {
      const program = this.getParameter(this.CURRENT_PROGRAM) as WebGLProgram | null;
      if (program && this.getUniformLocation(program, "clock")) {
        state.draws++;
        state.instances = args[3];
        state.frames[state.tick] = (state.frames[state.tick] ?? 0) + 1;
        if (state.checkMarks) {
          // Mark rows: link, start, duration, size, style (4), end, flags, sparse, 0.
          const previous = this.getParameter(this.ARRAY_BUFFER_BINDING);
          this.bindBuffer(
            this.ARRAY_BUFFER,
            this.getVertexAttrib(0, this.VERTEX_ATTRIB_ARRAY_BUFFER_BINDING),
          );
          const data = new Float32Array(args[3] * 12);
          this.getBufferSubData(this.ARRAY_BUFFER, 0, data);
          this.bindBuffer(this.ARRAY_BUFFER, previous);
          state.denseMarks = 0;
          for (let at = 10; at < data.length; at += 12)
            if ((data[at] ?? 0) < 0.5) state.denseMarks++;
        }
      }
      if (program && this.getUniformLocation(program, "flowClock")) {
        state.streamDraws++;
        state.streamInstances = args[3];
        if (state.hideStreams) {
          report();
          return;
        }
      }
      draw.apply(this, args);
      const error = this.getError();
      if (error) state.errors.push(error);
      report();
    };
    const prototypes = [];
    if (typeof CanvasRenderingContext2D !== "undefined")
      prototypes.push(CanvasRenderingContext2D.prototype);
    if (typeof OffscreenCanvasRenderingContext2D !== "undefined")
      prototypes.push(OffscreenCanvasRenderingContext2D.prototype);
    for (const prototype of prototypes) {
      const text = prototype.fillText;
      prototype.fillText = function (...args) {
        // Link labels read "HTTP/2 · 20/s".
        if (/ · [0-9.,]+\/s$/u.test(args[0])) state.text.push(args[0]);
        text.apply(this, args);
        report();
      };
    }
  });
}
/** A sandbox board with live traffic. Users send requests to one API server. */
async function liveBoard(page: Page) {
  const board = await trafficBoard(page);
  await clearBoardSelection(page);
  await expect(board.locator("canvas")).toBeVisible();
  return board;
}
async function live(page: Page) {
  const board = await liveBoard(page);
  // This helper tests individual pulses. Busy-stream behavior has separate cases below.
  // A link below about 48 requests per second shows each sampled mark, with no stream.
  await trafficRate(page, 20);
  // Touch screens show no zoom output; their board starts at full size.
  const zoom = page.getByLabel("Zoom", { exact: true });
  for (
    let i = 0;
    i < 8 && (await zoom.isVisible()) && Number.parseInt(await zoom.innerText(), 10) < 65;
    i++
  )
    await page.getByRole("button", { name: "Zoom in", exact: true }).click();
  await watchLive(page, "0.25");
  await expect.poll(() => board.getAttribute("data-pulse-count").then(Number)).toBeGreaterThan(0);
  return board;
}
test("camera culling removes offscreen pulse work and restores the paused marks on return", async ({
  page,
  browserName,
}) => {
  webglRendererOnly(browserName);
  await probe(page);
  const board = await live(page);
  await expect(board).toHaveAttribute("data-renderer", "webgl");
  await pauseLive(page);
  await expect(board).toHaveAttribute("data-traffic", "paused");
  const initial = await page.evaluate(() => window.trafficProbe.instances);
  expect(initial).toBeGreaterThan(0);
  const pan = async (deltaX: number) =>
    board.evaluate((element, delta) => {
      element.dispatchEvent(
        new WheelEvent("wheel", { deltaX: delta, bubbles: true, cancelable: true }),
      );
    }, deltaX);
  await pan(10000);
  await expect.poll(() => page.evaluate(() => window.trafficProbe.instances)).toBe(0);
  await pan(-10000);
  await expect.poll(() => page.evaluate(() => window.trafficProbe.instances)).toBe(initial);
  expect(await page.evaluate(() => window.trafficProbe.errors)).toEqual([]);
});
test("busy streams keep their pixels and retained addresses after a camera round trip", async ({
  page,
  browserName,
}) => {
  webglRendererOnly(browserName);
  await probe(page);
  const board = await liveBoard(page);
  await expect(board).toHaveAttribute("data-renderer", "webgl");
  await renderProbeCommand(page, "trafficProbe", { checkMarks: true });
  await watchLive(page, "4");
  await expect
    .poll(() => page.evaluate(() => window.trafficProbe.streamInstances))
    .toBeGreaterThan(0);
  // A busy link draws a stream. Only one mark in four stays over it, for direction.
  await expect.poll(() => page.evaluate(() => window.trafficProbe.denseMarks)).toBe(0);
  await pauseLive(page);
  await expect(board).toHaveAttribute("data-traffic", "paused");
  const visible = await board.screenshot();
  const initial = await page.evaluate(() => window.trafficProbe.streamInstances);
  const uploads = await page.evaluate(() => window.trafficProbe.streamUploads);
  expect(uploads).toBeGreaterThan(0);
  const pan = async (deltaX: number) => {
    const before = await page.evaluate(() => window.trafficProbe.tick);
    await board.evaluate(
      (element, delta) =>
        element.dispatchEvent(
          new WheelEvent("wheel", { deltaX: delta, bubbles: true, cancelable: true }),
        ),
      deltaX,
    );
    await expect.poll(() => page.evaluate(() => window.trafficProbe.tick)).toBeGreaterThan(before);
  };
  await pan(1);
  await pan(-1);
  expect(await page.evaluate(() => window.trafficProbe.streamUploads)).toBe(uploads);
  await pan(10000);
  expect(await page.evaluate(() => window.trafficProbe.streamInstances)).toBe(0);
  await pan(-10000);
  expect(await page.evaluate(() => window.trafficProbe.streamInstances)).toBe(initial);
  expect(Buffer.compare(visible, await board.screenshot())).toBe(0);
  // Prove that the image contains stream pixels, not only static board geometry.
  await renderProbeCommand(page, "trafficProbe", { hideStreams: true });
  await pan(1);
  await pan(-1);
  expect(Buffer.compare(visible, await board.screenshot())).not.toBe(0);
  await renderProbeCommand(page, "trafficProbe", { hideStreams: false });
  await pan(1);
  await pan(-1);
  expect(Buffer.compare(visible, await board.screenshot())).toBe(0);
  expect(await page.evaluate(() => window.trafficProbe.errors)).toEqual([]);
});
test("live binary traffic draws once per frame and pause freezes the board", async ({
  page,
  browserName,
}) => {
  webglRendererOnly(browserName);
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await probe(page);
  const board = await live(page);
  await expect(board).toHaveAttribute("data-renderer", "webgl");
  await page.waitForTimeout(600);
  await renderProbeCommand(page, "trafficProbe", { draws: 0, frames: {} });
  const before = await board.screenshot();
  await page.waitForTimeout(200);
  expect(Buffer.compare(before, await board.screenshot())).not.toBe(0);
  const stats = await page.evaluate(() => window.trafficProbe);
  expect(stats.draws).toBeGreaterThan(3);
  expect(Math.max(...Object.values(stats.frames))).toBe(1);
  expect(stats.errors).toEqual([]);
  await pauseLive(page);
  await expect(board).toHaveAttribute("data-traffic", "paused");
  const paused = await board.screenshot();
  await page.waitForTimeout(200);
  expect(Buffer.compare(paused, await board.screenshot())).toBe(0);
  const draws = await page.evaluate(() => window.trafficProbe.draws);
  await page.waitForTimeout(200);
  expect(await page.evaluate(() => window.trafficProbe.draws)).toBe(draws);
  await page.getByRole("button", { name: "Watch live", exact: true }).click();
  await expect(board).toHaveAttribute("data-traffic", "running");
  await expect.poll(() => page.evaluate(() => window.trafficProbe.draws)).toBeGreaterThan(draws);
  expect(errors).toEqual([]);
});
// The last step counts WebGL pulse draws, so this is a WebGL renderer case.
test("reduced motion uses fixed flow arrows and counts without pulse draws", async ({
  page,
  browserName,
}) => {
  webglRendererOnly(browserName);
  await page.emulateMedia({ reducedMotion: "reduce" });
  await probe(page);
  const board = await live(page);
  await expect(board).toHaveAttribute("data-traffic", "reduced");
  // A narrow board can omit the rate when the trace is too short for its label.
  await board.focus();
  for (
    let step = 0;
    step < 4 && !(await page.evaluate(() => window.trafficProbe.text.length));
    step++
  )
    await page.keyboard.press("=");
  await expect.poll(() => page.evaluate(() => window.trafficProbe.text.length)).toBeGreaterThan(0);
  await page.evaluate(async () => {
    for (let i = 0; i < 60; i++)
      await new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
  });
  expect(await page.evaluate(() => window.trafficProbe.draws)).toBe(0);
  // Pause also freezes the one-second count and gauge updates.
  await pauseLive(page);
  const before = await board.screenshot();
  await page.waitForTimeout(200);
  expect(Buffer.compare(before, await board.screenshot())).toBe(0);
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await expect(board).toHaveAttribute("data-traffic", "paused");
  await page.getByRole("button", { name: "Watch live", exact: true }).click();
  await expect.poll(() => page.evaluate(() => window.trafficProbe.draws)).toBeGreaterThan(0);
});
test("Canvas fallback shows live traffic and keeps a paused frame fixed", async ({ page }) => {
  await probe(page, true);
  const board = await live(page);
  await expect(board).toHaveAttribute("data-renderer", "canvas");
  await page.waitForTimeout(500);
  const before = await board.screenshot();
  await page.waitForTimeout(200);
  expect(Buffer.compare(before, await board.screenshot())).not.toBe(0);
  await pauseLive(page);
  await expect(board).toHaveAttribute("data-traffic", "paused");
  const paused = await board.screenshot();
  await page.waitForTimeout(200);
  expect(Buffer.compare(paused, await board.screenshot())).toBe(0);
  expect(await page.evaluate(() => window.trafficProbe.draws)).toBe(0);
});

for (const canvasOnly of [false, true]) {
  test(`heavy real traffic uses ${canvasOnly ? "Canvas" : "WebGL"} streams and preserves pause and reduced motion`, async ({
    page,
    browserName,
  }) => {
    if (!canvasOnly) webglRendererOnly(browserName);
    const errors: string[] = [];
    page.on("pageerror", (error) => errors.push(error.message));
    await probe(page, canvasOnly);
    const board = await liveBoard(page);
    await expect(board).toHaveAttribute("data-renderer", canvasOnly ? "canvas" : "webgl");
    if (!canvasOnly) await renderProbeCommand(page, "trafficProbe", { checkMarks: true });
    await watchLive(page, "4");
    await expect
      .poll(() => board.getAttribute("data-stream-count").then(Number))
      .toBeGreaterThan(0);
    if (!canvasOnly) {
      await expect
        .poll(() => page.evaluate(() => window.trafficProbe.streamDraws))
        .toBeGreaterThan(2);
      // Busy links draw streams with only their sparse direction marks.
      await expect.poll(() => page.evaluate(() => window.trafficProbe.denseMarks)).toBe(0);
    }
    await pauseLive(page);
    await expect(board).toHaveAttribute("data-traffic", "paused");
    const paused = await board.screenshot();
    await page.waitForTimeout(200);
    expect(Buffer.compare(paused, await board.screenshot())).toBe(0);
    await page.emulateMedia({ reducedMotion: "reduce" });
    await expect(board).toHaveAttribute("data-stream-count", "0");
    await page.getByRole("button", { name: "Watch live", exact: true }).click();
    const before = await page.evaluate(() => window.trafficProbe.streamDraws);
    await page.waitForTimeout(400);
    expect(await page.evaluate(() => window.trafficProbe.streamDraws)).toBe(before);
    expect(await page.evaluate(() => window.trafficProbe.errors)).toEqual([]);
    expect(errors).toEqual([]);
  });
}
