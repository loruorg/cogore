import { expect, it, vi } from "vitest";
import { DrawingBuffer } from "./gl-resize";
import { RendererUnavailableError } from "./renderer-capacity";

function fixture() {
  const canvas = { width: 300, height: 150, style: { width: "", height: "" } };
  const fence = {};
  const gl = {
    SYNC_GPU_COMMANDS_COMPLETE: 0x9117,
    TIMEOUT_EXPIRED: 0x911b,
    WAIT_FAILED: 0x911d,
    ALREADY_SIGNALED: 0x911a,
    fenceSync: vi.fn(() => fence),
    clientWaitSync: vi.fn(() => 0x911b),
    deleteSync: vi.fn(),
    flush: vi.fn(),
    viewport: vi.fn(),
  };
  const buffer = new DrawingBuffer(
    canvas as HTMLCanvasElement,
    gl as unknown as WebGL2RenderingContext,
  );
  buffer.resize(800, 600, 2);
  expect(buffer.ready()).toBe(true);
  buffer.didDraw();
  return { canvas, gl, fence, buffer };
}

it("keeps the old drawing buffer while the GPU is busy and applies only the latest size", () => {
  const { canvas, gl, fence, buffer } = fixture();
  expect(gl.fenceSync).not.toHaveBeenCalled();
  buffer.resize(600, 400, 1.5);
  expect(canvas).toMatchObject({ width: 1600, height: 1200, style: { width: "600px" } });
  expect(buffer.ready()).toBe(false);
  expect(gl.fenceSync).toHaveBeenCalledExactlyOnceWith(gl.SYNC_GPU_COMMANDS_COMPLETE, 0);
  expect(gl.flush).toHaveBeenCalledOnce();
  expect(buffer.ready()).toBe(false);
  expect(gl.clientWaitSync).toHaveBeenCalledExactlyOnceWith(fence, 0, 0);
  buffer.resize(500, 300, 1);
  expect(buffer.ready()).toBe(false);
  expect(canvas.width).toBe(1600);
  gl.clientWaitSync.mockReturnValue(gl.ALREADY_SIGNALED);
  expect(buffer.ready()).toBe(true);
  expect(canvas).toMatchObject({ width: 500, height: 300 });
  expect(gl.viewport).toHaveBeenLastCalledWith(0, 0, 500, 300);
  expect(gl.deleteSync).toHaveBeenCalledExactlyOnceWith(fence);
  expect(buffer.pending).toBe(false);
  expect(buffer.ready()).toBe(true);
  expect(gl.fenceSync).toHaveBeenCalledOnce();
});

it("cancels a reverted resize and releases a pending fence on destruction", () => {
  const { canvas, gl, buffer } = fixture();
  buffer.resize(500, 300, 1);
  expect(buffer.ready()).toBe(false);
  buffer.resize(800, 600, 2);
  expect(buffer.pending).toBe(false);
  expect(buffer.ready()).toBe(true);
  expect(gl.clientWaitSync).not.toHaveBeenCalled();
  expect(gl.deleteSync).toHaveBeenCalledOnce();
  expect(canvas).toMatchObject({ width: 1600, height: 1200 });
  buffer.resize(400, 300, 1);
  buffer.ready();
  buffer.destroy();
  buffer.destroy();
  expect(gl.deleteSync).toHaveBeenCalledTimes(2);
});

it("reports GPU fence failure for Canvas recovery without clearing the old image", () => {
  const { canvas, gl, buffer } = fixture();
  buffer.resize(500, 300, 1);
  buffer.ready();
  gl.clientWaitSync.mockReturnValue(gl.WAIT_FAILED);
  expect(() => buffer.ready()).toThrow(RendererUnavailableError);
  expect(canvas).toMatchObject({ width: 1600, height: 1200 });
  expect(gl.deleteSync).toHaveBeenCalledOnce();
});
