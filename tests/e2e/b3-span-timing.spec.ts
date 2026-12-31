import { writeFile } from "node:fs/promises";
import { expect, type Page, test } from "@playwright/test";
import type { Span } from "../../packages/schema/src/index";
import { oxblood, whiteMask } from "../../packages/ui/src/themes";
import { installRenderProbe } from "./support/renderer-probe";
import { spanTimingOrigin } from "./support/span-timing-origin";
import { webglRendererOnly } from "./support/webgl";

type Reading = {
  durations: number[];
  starts: number[];
  streamDurations: number[];
  traceLengths: number[];
  canvasPhases: number[];
  now: number;
  returned: number;
  speed: number;
};
declare global {
  interface Window {
    spanFixture: {
      configure(
        span?: Span,
        streams?: boolean,
        version?: 1 | 2,
        native?: boolean,
      ): Promise<Reading>;
      read(): Reading;
      control(running: boolean, speed?: number): Promise<Reading>;
      seek(time: number): Promise<void>;
    };
    spanGpu: {
      pulseDurations: number[];
      pulseStarts: number[];
      streamDurations: number[];
      draws: number;
      streamDraws: number;
      clock: number;
      flowClock: number;
      errors: number[];
    };
  }
}
let origin: Awaited<ReturnType<typeof spanTimingOrigin>>;
test.beforeAll(async () => {
  origin = await spanTimingOrigin();
});
test.afterAll(async () => {
  await origin?.close();
});
const references: [Span | undefined, number][] = [
  ["chip", 1],
  ["node", 100],
  ["rack", 1000],
  ["datacenter", 1000],
  ["region", 1_000_000],
  ["planet", 1_000_000],
  [undefined, 1_000_000],
];
const duration = (ns: number, reference: number) =>
  Math.min(2000, Math.max(260, 320 * (1 + Math.log10(1 + ns / reference))));
async function present(page: Page) {
  await page.evaluate(async () => {
    await new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
    await new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
  });
}
/** A board image that differs from `prior`: the first image of a new span reached the screen. */
async function nextImage(board: ReturnType<Page["locator"]>, prior: Buffer) {
  let screenshot: Buffer = Buffer.alloc(0);
  await expect
    .poll(async () => {
      screenshot = await board.screenshot();
      return Buffer.compare(prior, screenshot);
    })
    .not.toBe(0);
  return screenshot;
}
/**
 * True when pulses moved between two images: each image has more than 4 signal pixels that
 * the other image does not have, spread over more than 40 rows (both links). Text has the
 * signal color in the light theme, so only changed pixels count.
 */
async function pulsesMoved(page: Page, before: Buffer, after: Buffer, theme: "dark" | "light") {
  const hex = (theme === "dark" ? oxblood : whiteMask).colors.signal;
  const signal = [1, 3, 5].map((at) => Number.parseInt(hex.slice(at, at + 2), 16));
  return page.evaluate(
    async ({ images, signal }) => {
      const read = async (bytes: string) => {
        const image = new Image();
        image.src = `data:image/png;base64,${bytes}`;
        await image.decode();
        const canvas = document.createElement("canvas");
        canvas.width = image.width;
        canvas.height = image.height;
        const context = canvas.getContext("2d");
        if (!context) throw Error("The test image cannot be read.");
        context.drawImage(image, 0, 0);
        return {
          width: canvas.width,
          pixels: context.getImageData(0, 0, canvas.width, canvas.height).data,
        };
      };
      const [a, b] = await Promise.all(images.map(read));
      if (!a || !b || a.pixels.length !== b.pixels.length) return false;
      return [
        [a, b],
        [b, a],
      ].every(([image, other]) => {
        if (!image || !other) return false;
        let first = Infinity,
          last = -Infinity,
          count = 0;
        for (let at = 0; at < image.pixels.length; at += 4) {
          if (
            !signal.every(
              (channel, index) => Math.abs(channel - (image.pixels[at + index] ?? 0)) < 8,
            ) ||
            [0, 1, 2].every((index) => image.pixels[at + index] === other.pixels[at + index])
          )
            continue;
          const y = Math.floor(at / 4 / image.width);
          first = Math.min(first, y);
          last = Math.max(last, y);
          count++;
        }
        return count > 4 && last - first > 40;
      });
    },
    { images: [before.toString("base64"), after.toString("base64")], signal },
  );
}

for (const theme of ["dark", "light"] as const) {
  for (const canvas of [false, true]) {
    test(`${theme} ${canvas ? "Canvas" : "worker WebGL"} keeps all span timings and controls`, async ({
      page,
      browserName,
    }, info) => {
      if (!canvas) webglRendererOnly(browserName);
      test.setTimeout(120_000);
      const errors: string[] = [];
      page.on("pageerror", (error) => errors.push(error.message));
      await page.setViewportSize(
        info.project.use.isMobile ? { width: 390, height: 844 } : { width: 1440, height: 900 },
      );
      await page.emulateMedia({ colorScheme: theme, reducedMotion: "no-preference" });
      if (!canvas)
        await installRenderProbe(page, "spanGpu", (channel) => {
          const state = {
            pulseDurations: [] as number[],
            pulseStarts: [] as number[],
            streamDurations: [] as number[],
            draws: 0,
            streamDraws: 0,
            clock: 0,
            flowClock: 0,
            errors: [] as number[],
          };
          const gl = WebGL2RenderingContext.prototype;
          const textures = new WeakMap<WebGLTexture, number[]>();
          for (const name of ["texImage2D", "texSubImage2D"] as const) {
            const original = gl[name];
            Reflect.set(gl, name, function (this: WebGL2RenderingContext, ...args: unknown[]) {
              const data = args[8];
              if (data instanceof Float32Array) {
                const texture = this.getParameter(this.TEXTURE_BINDING_2D) as WebGLTexture | null;
                if (texture) textures.set(texture, Array.from(data.subarray(0, 8)));
              }
              return Reflect.apply(original, this, args);
            });
          }
          const draw = gl.drawArraysInstanced;
          gl.drawArraysInstanced = function (...args) {
            const program = this.getParameter(this.CURRENT_PROGRAM) as WebGLProgram | null;
            const clock = program && this.getUniformLocation(program, "clock");
            const flowClock = program && this.getUniformLocation(program, "flowClock");
            if (program && clock) {
              state.draws++;
              state.clock = this.getUniform(program, clock);
              const previous = this.getParameter(this.ARRAY_BUFFER_BINDING);
              const buffer = this.getVertexAttrib(0, this.VERTEX_ATTRIB_ARRAY_BUFFER_BINDING);
              this.bindBuffer(this.ARRAY_BUFFER, buffer);
              const size = Math.min(
                this.getBufferParameter(this.ARRAY_BUFFER, this.BUFFER_SIZE),
                args[3] * 48,
              );
              const data = new Float32Array(size / 4);
              this.getBufferSubData(this.ARRAY_BUFFER, 0, data);
              state.pulseDurations = Array.from(
                { length: data.length / 12 },
                (_, index) => data[index * 12 + 2] ?? 0,
              );
              state.pulseStarts = Array.from(
                { length: data.length / 12 },
                (_, index) => data[index * 12 + 1] ?? 0,
              );
              this.bindBuffer(this.ARRAY_BUFFER, previous);
            }
            if (program && flowClock) {
              state.streamDraws++;
              state.flowClock = this.getUniform(program, flowClock);
              const previous = this.getParameter(this.ACTIVE_TEXTURE);
              const location = this.getUniformLocation(program, "streamInfo");
              const unit = location && this.getUniform(program, location);
              this.activeTexture(this.TEXTURE0 + unit);
              const texture = this.getParameter(this.TEXTURE_BINDING_2D);
              const data = textures.get(texture);
              if (data) state.streamDurations = [data[3] ?? 0, data[7] ?? 0];
              this.activeTexture(previous);
            }
            draw.apply(this, args);
            const error = this.getError();
            if (error) state.errors.push(error);
            // Read the finished test image after the OffscreenCanvas drawing task.
            // This probe makes no performance claim.
            this.finish();
            const result = { ...state };
            setTimeout(() => channel.publish(result), 0);
          };
          channel.command(() => {});
          channel.publish(state);
        });
      await page.goto(`${origin.url}/?theme=${theme}${canvas ? "&canvas" : ""}`);
      const board = page.getByRole("application", { name: "System board", exact: true });
      await expect(board).toHaveAttribute("data-renderer", canvas ? "canvas" : "webgl");
      if (!canvas) await expect(board).toHaveAttribute("data-renderer-worker", "true");
      const readings = [];
      const nativeReadings = [];
      let regionTiming: Reading | undefined;
      for (const [span, reference] of references) {
        // The image before this span: the empty board or the last image of the previous span.
        const prior = await board.screenshot();
        const reading = await page.evaluate((span) => window.spanFixture.configure(span), span);
        const expected = [1, 1, 1, 1, 80, 80, 80, 80].map((ns) => duration(ns, reference));
        reading.durations.forEach((value, index) => {
          expect(value).toBeCloseTo(expected[index] ?? 0, 3);
        });
        expect(reading.starts[1]).toBeCloseTo(expected[0] ?? 0, 3);
        expect(reading.starts[5]).toBeCloseTo(expected[4] ?? 0, 3);
        if (span === "chip")
          expect((reading.durations[4] ?? 0) / (reading.durations[0] ?? 1)).toBeGreaterThanOrEqual(
            2,
          );
        const streamExpected = [1, 80].map((ns) =>
          duration(2 ** (Math.round(256 * Math.log2(1 + ns)) / 256) - 1, reference),
        );
        reading.streamDurations.forEach((value, index) => {
          expect(value).toBeCloseTo(streamExpected[index] ?? 0, 3);
        });
        if (!canvas)
          await expect
            .poll(() => page.evaluate(() => [...new Set(window.spanGpu.pulseDurations)]))
            .toEqual([...new Set(expected.map(Math.fround))]);
        await expect(board).toHaveAttribute("data-traffic", "paused");
        if (!canvas) await expect.poll(() => page.evaluate(() => window.spanGpu.clock)).toBe(200);
        await present(page);
        const pulse = await nextImage(board, prior);
        await writeFile(info.outputPath(`${span ?? "default"}-${theme}.png`), pulse);
        await page.evaluate(() => window.spanFixture.seek(317));
        if (!canvas) await expect.poll(() => page.evaluate(() => window.spanGpu.clock)).toBe(317);
        await present(page);
        // The worker image can reach the screen a frame late on a busy device.
        await expect
          .poll(async () => pulsesMoved(page, pulse, await board.screenshot(), theme))
          .toBe(true);
        if (span === "region") regionTiming = reading;
        if (span === undefined) {
          expect(reading.durations).toEqual(regionTiming?.durations);
          expect(reading.streamDurations).toEqual(regionTiming?.streamDurations);
        }
        readings.push({ span: span ?? "default", ...reading });
        const stream = await page.evaluate(
          (span) => window.spanFixture.configure(span, true),
          span,
        );
        expect(stream.durations).toHaveLength(60);
        await expect
          .poll(() => board.getAttribute("data-stream-count").then(Number))
          .toBeGreaterThan(0);
        if (!canvas)
          await expect
            .poll(() => page.evaluate(() => window.spanGpu.streamDurations))
            .toEqual(streamExpected.map(Math.fround));
        await present(page);
        const phase = await board.screenshot();
        await page.evaluate(() => window.spanFixture.seek(317));
        if (canvas) {
          await expect
            .poll(async () => {
              const read = await page.evaluate(() => window.spanFixture.read());
              return read.canvasPhases.every(
                (value, index) =>
                  Math.abs(
                    value +
                      (317 * (read.traceLengths[index] ?? 0)) / (read.streamDurations[index] ?? 1),
                  ) < 0.001,
              );
            })
            .toBe(true);
        } else await expect.poll(() => page.evaluate(() => window.spanGpu.flowClock)).toBe(317);
        await present(page);
        // The worker image can reach the screen a frame late on a busy device.
        await expect.poll(async () => Buffer.compare(phase, await board.screenshot())).not.toBe(0);
        const native = await page.evaluate(
          (span) => window.spanFixture.configure(span, false, 2, true),
          span,
        );
        const nativeExpected = [200_000_000, 100_000_000].map((ns) =>
          Math.fround(duration(ns, reference)),
        );
        expect(native.durations).toEqual(nativeExpected);
        // The native link is busy, so it shows a stream and only its sparse direction marks.
        // Each drawn mark must carry the exact duration of the native pulse it draws.
        if (!canvas)
          await expect
            .poll(async () => {
              const gpu = await page.evaluate(() => window.spanGpu);
              return gpu.pulseStarts.length > 0 &&
                gpu.pulseStarts.every((start, index) => {
                  const pulse = native.starts.indexOf(start);
                  return pulse >= 0 && gpu.pulseDurations[index] === nativeExpected[pulse];
                })
                ? "drawn with native durations"
                : JSON.stringify({ gpu: [gpu.pulseStarts, gpu.pulseDurations], native });
            })
            .toBe("drawn with native durations");
        expect(native.streamDurations[0]).toBeCloseTo(
          duration(2 ** (1623 / 256) - 1, reference),
          3,
        );
        nativeReadings.push({ span: span ?? "default", ...native });
      }
      const before = await page.evaluate(() => window.spanFixture.configure("chip"));
      await page.evaluate(() => window.spanFixture.control(true, 4));
      await expect
        .poll(() => page.evaluate(() => window.spanFixture.read().now))
        .toBeGreaterThan(before.now + 50);
      const pause = await page.evaluate(() => window.spanFixture.control(false, 4));
      expect(pause.durations).toEqual(before.durations);
      expect(pause.speed).toBe(4);
      if (!canvas)
        await expect
          .poll(() => page.evaluate(() => window.spanGpu.clock))
          .toBeCloseTo(pause.now, 3);
      await present(page);
      const frozen = await board.screenshot();
      await page.waitForTimeout(200);
      expect(Buffer.compare(frozen, await board.screenshot())).toBe(0);
      expect((await page.evaluate(() => window.spanFixture.read())).now).toBe(pause.now);
      await page.emulateMedia({ reducedMotion: "reduce" });
      await page.evaluate(() => window.spanFixture.configure("chip", true));
      await page.evaluate(() => window.spanFixture.control(true));
      await expect(board).toHaveAttribute("data-traffic", "reduced");
      await expect(board).toHaveAttribute("data-stream-count", "0");
      await present(page);
      // The worker can still present the paused frame after the DOM has changed.
      const reduced = await nextImage(board, frozen);
      await page.waitForTimeout(200);
      expect(Buffer.compare(reduced, await board.screenshot())).toBe(0);
      if (!canvas) expect(await page.evaluate(() => window.spanGpu.errors)).toEqual([]);
      expect((await page.evaluate(() => window.spanFixture.read())).returned).toBe(23);
      expect(errors).toEqual([]);
      await info.attach("span-timing", {
        body: JSON.stringify({ fixture: origin.directory, readings, nativeReadings }),
        contentType: "application/json",
      });
    });
  }
}
