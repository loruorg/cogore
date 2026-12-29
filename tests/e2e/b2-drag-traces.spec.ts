import { expect, type Page, test } from "@playwright/test";
import source from "../../packages/content/levels/signal/signal-01.json" with { type: "json" };
import { fittedCamera, zoomLevel } from "./support/a1-play";
import { exportBoard, importBoard } from "./support/a1-sandbox";
import { installRenderProbe } from "./support/renderer-probe";
import { webglRendererOnly } from "./support/webgl";

type Point = { x: number; y: number };
declare global {
  interface Window {
    dragPointerId: number | null;
    dragProbe: {
      paths: Point[][];
      errors: number[];
      traceAllocations: number;
      streamUploads: number;
      pointerId: number | null;
    };
  }
}

function fixture() {
  return {
    schema: 1,
    catalogVersion: "1",
    snapshot: {
      meta: {
        schema: 1,
        catalogVersion: "1",
        priceTable: "2026-10",
        title: "Drag test",
        seed: "1",
        levelId: null,
        stageId: null,
        createdAt: "2026-10-03T00:00:00Z",
        routing: "trace",
      },
      nodes: Object.fromEntries(
        [...source.given.parts, ...source.given.zones].map((part, index) => {
          const { id, ...fields } = part;
          const props = { ...fields.props } as Record<string, unknown>;
          delete props.readsPerVcpu;
          delete props.writesPerVcpu;
          return [
            id,
            {
              ...fields,
              props,
              locked: false,
              kind: "w" in fields ? "zone" : "part",
              label: "",
              z: String(index),
              v: 1,
            },
          ];
        }),
      ),
      links: Object.fromEntries(
        source.given.connections.map((link) => [link.id, { ...link, v: 1 }]),
      ),
    },
  };
}

async function probe(page: Page, canvasOnly: boolean) {
  await page.addInitScript(() => {
    window.dragPointerId = null;
    document.addEventListener("pointerdown", (event) => {
      if (event.target instanceof Element && event.target.closest('[role="application"]'))
        window.dragPointerId = event.pointerId;
    });
  });
  if (canvasOnly) {
    await page.addInitScript(() => {
      const state = {
        paths: [] as Point[][],
        errors: [] as number[],
        traceAllocations: 0,
        streamUploads: 0,
        pointerId: null as number | null,
      };
      window.dragProbe = state;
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
      const ctx = CanvasRenderingContext2D.prototype;
      const paths = new WeakMap<CanvasRenderingContext2D, Point[]>();
      const begin = ctx.beginPath,
        move = ctx.moveTo,
        line = ctx.lineTo,
        stroke = ctx.stroke,
        fill = ctx.fillRect;
      ctx.beginPath = function () {
        paths.set(this, []);
        begin.call(this);
      };
      ctx.moveTo = function (x, y) {
        paths.get(this)?.push({ x, y });
        move.call(this, x, y);
      };
      ctx.lineTo = function (x, y) {
        paths.get(this)?.push({ x, y });
        line.call(this, x, y);
      };
      ctx.fillRect = function (x, y, w, h) {
        if (
          this.canvas.closest('[role="application"]') &&
          x === 0 &&
          y === 0 &&
          w === this.canvas.clientWidth
        )
          state.paths = [];
        fill.call(this, x, y, w, h);
      };
      ctx.stroke = function (this: CanvasRenderingContext2D, path?: Path2D) {
        // Links are 1.5 units wide (2.5 when selected); part outlines are hairlines.
        if (this.canvas.closest('[role="application"]') && this.lineWidth === 1.5) {
          const points = paths.get(this);
          if (points && points.length > 1) state.paths.push(points.map((point) => ({ ...point })));
        }
        Reflect.apply(stroke, this, path ? [path] : []);
      };
    });
    return;
  }
  await installRenderProbe(page, "dragProbe", (channel) => {
    const state = {
      paths: [] as Point[][],
      errors: [] as number[],
      traceAllocations: 0,
      streamUploads: 0,
      pointerId: null as number | null,
    };
    channel.publish(state);
    const textures = new WeakMap<WebGLTexture, { data: Float32Array; allocations: number }>();
    const gl = WebGL2RenderingContext.prototype;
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
    const image = gl.texImage2D,
      sub = gl.texSubImage2D,
      draw = gl.drawArraysInstanced;
    gl.texImage2D = function (this: WebGL2RenderingContext, ...args: unknown[]) {
      Reflect.apply(image, this, args);
      const texture = this.getParameter(this.TEXTURE_BINDING_2D) as WebGLTexture | null;
      const data = args[8];
      if (texture && args[2] === this.RGBA32F && data instanceof Float32Array)
        textures.set(texture, {
          data: data.slice(),
          allocations: (textures.get(texture)?.allocations ?? 0) + 1,
        });
    } as typeof image;
    gl.texSubImage2D = function (this: WebGL2RenderingContext, ...args: unknown[]) {
      Reflect.apply(sub, this, args);
      const texture = this.getParameter(this.TEXTURE_BINDING_2D) as WebGLTexture | null;
      const data = args[8],
        retained = texture && textures.get(texture);
      if (retained && data instanceof Float32Array && args[4] === 1024) {
        const start = Number(args[9] ?? 0),
          count = Number(args[5]) * 1024 * 4;
        retained.data.set(data.subarray(start, start + count), Number(args[3]) * 1024 * 4);
      }
    } as typeof sub;
    gl.drawArraysInstanced = function (...args) {
      const program = this.getParameter(this.CURRENT_PROGRAM) as WebGLProgram | null;
      if (program && this.getUniformLocation(program, "traces")) {
        const active = this.getParameter(this.ACTIVE_TEXTURE) as number;
        this.activeTexture(this.TEXTURE0);
        const texture = this.getParameter(this.TEXTURE_BINDING_2D) as WebGLTexture | null;
        this.activeTexture(active);
        const retained = texture && textures.get(texture);
        if (retained) {
          state.traceAllocations = retained.allocations;
          state.paths = [];
          for (let link = 0; link < 2; link++) {
            const first = retained.data[link * 4] ?? 0,
              count = retained.data[link * 4 + 1] ?? 0;
            const points = [];
            for (let index = 0; index < count; index++)
              points.push({
                x: retained.data[(first + index) * 4] ?? 0,
                y: retained.data[(first + index) * 4 + 1] ?? 0,
              });
            state.paths.push(points);
          }
        }
      }
      draw.apply(this, args);
      const error = this.getError();
      if (error) state.errors.push(error);
      channel.publish({ ...state });
    };
  });
}

const exported = exportBoard;

/** Parts take the default package size. Zones keep their own size. */
const rects = [...source.given.parts, ...source.given.zones].map((node) => ({
  x: node.x,
  y: node.y,
  w: "w" in node ? node.w : 144,
  h: "h" in node ? node.h : 88,
}));

function dragCase(canvasOnly: boolean, zone: boolean) {
  return async ({ page, browserName }: { page: Page; browserName: string }) => {
    if (!canvasOnly) webglRendererOnly(browserName);
    const errors: string[] = [];
    page.on("pageerror", (error) => errors.push(error.message));
    await probe(page, canvasOnly);
    await page.goto("/sandbox");
    const board = page.getByRole("application", { name: "System board", exact: true });
    await expect(board).toBeVisible();
    await importBoard(page, fixture(), "drag.cogore.json");
    await expect(board).toHaveAttribute("data-renderer", canvasOnly ? "canvas" : "webgl", {
      timeout: 15_000,
    });
    // A short live run puts traffic on the traces. Pause keeps it on the board.
    const controls = page.getByRole("region", { name: "Simulation controls" });
    await controls.getByRole("button", { name: "Watch live", exact: true }).click();
    await expect(page.getByLabel("Simulation time")).toBeVisible();
    await expect.poll(() => board.getAttribute("data-pulse-count").then(Number)).toBeGreaterThan(0);
    await controls.getByRole("button", { name: "Pause", exact: true }).click();
    await expect(controls.getByRole("button", { name: "Watch live", exact: true })).toBeEnabled();
    await expect(board).toHaveAttribute("data-traffic", "paused");
    await page.getByRole("button", { name: "Fit", exact: true }).click();
    const camera = await fittedCamera(page, rects);
    await expect(zoomLevel(page)).toHaveText(`${Math.round(camera.zoom * 100)}%`);
    // A camera flight takes at most 700 ms.
    await page.waitForTimeout(750);
    const before = await exported(page);
    const bounds = await board.boundingBox();
    if (!bounds) throw new Error("Board bounds are missing.");
    const start = {
      x: bounds.x + camera.x + (zone ? 184 : 264) * camera.zoom,
      y: bounds.y + camera.y + (zone ? 48 : 144) * camera.zoom,
    };
    const delta = 48;
    // The API to database trace leaves the right edge of the API server package.
    const trace = () =>
      page.evaluate(() =>
        window.dragProbe.paths.find((path) => Math.abs((path[0]?.x ?? 0) - 352) < 1),
      );
    await expect.poll(trace).toBeDefined();
    const original = await trace(),
      allocations = await page.evaluate(() => window.dragProbe.traceAllocations);
    const drag = async () => {
      await page.mouse.move(start.x, start.y);
      await page.mouse.down();
      await page.mouse.move(start.x, start.y + delta, { steps: 5 });
      await expect
        .poll(async () => (await trace())?.[0]?.y)
        .toBeCloseTo(144 + delta / camera.zoom, 1);
      const last = (await trace())?.at(-1);
      expect(last?.x).toBe(original?.at(-1)?.x);
      expect(last?.y).toBeCloseTo((original?.at(-1)?.y ?? 0) + (zone ? delta / camera.zoom : 0), 1);
      if (!canvasOnly) {
        expect(await page.evaluate(() => window.dragProbe.traceAllocations)).toBe(allocations);
        const uploads = await page.evaluate(() => window.dragProbe.streamUploads);
        await page.mouse.move(start.x, start.y + delta + 8, { steps: 2 });
        await expect
          .poll(async () => (await trace())?.[0]?.y)
          .toBeCloseTo(144 + (delta + 8) / camera.zoom, 1);
        await page.mouse.move(start.x, start.y + delta, { steps: 2 });
        await expect
          .poll(async () => (await trace())?.[0]?.y)
          .toBeCloseTo(144 + delta / camera.zoom, 1);
        expect(await page.evaluate(() => window.dragProbe.streamUploads)).toBe(uploads);
      }
    };
    await drag();
    const pointerId = await page.evaluate(() => window.dragPointerId);
    expect(pointerId).not.toBeNull();
    await board.dispatchEvent("pointercancel", { pointerId, pointerType: "mouse" });
    await page.mouse.up();
    await expect.poll(trace).toEqual(original);
    expect((await exported(page)).snapshot.nodes).toEqual(before.snapshot.nodes);
    await drag();
    await page.mouse.up();
    const after = await exported(page);
    expect(after.snapshot.nodes.api.y).toBe(Math.round((100 + delta / camera.zoom) / 8) * 8);
    if (zone) {
      expect(after.snapshot.nodes.db.y).toBe(after.snapshot.nodes.api.y);
      expect(after.snapshot.nodes["box-a"].y).toBe(Math.round((16 + delta / camera.zoom) / 8) * 8);
    } else expect(after.snapshot.nodes.db).toEqual(before.snapshot.nodes.db);
    await page.getByRole("button", { name: "Undo", exact: true }).click();
    expect((await exported(page)).snapshot.nodes).toEqual(before.snapshot.nodes);
    expect(await page.evaluate(() => window.dragProbe.errors)).toEqual([]);
    expect(errors).toEqual([]);
  };
}

test(
  "WebGL part drag updates attached traffic, cancels, and has one undo step",
  dragCase(false, false),
);
test(
  "Canvas part drag updates attached traces, cancels, and has one undo step",
  dragCase(true, false),
);
test("WebGL zone drag moves child parts and traffic together", dragCase(false, true));
test("Canvas zone drag moves child parts and traces together", dragCase(true, true));
