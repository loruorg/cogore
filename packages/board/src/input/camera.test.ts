import type { PartSpec } from "@cogore/schema";
import { afterEach, expect, it, vi } from "vitest";
import api from "../../../content/catalog/parts/svc.api.fast.json";
import { createDocument } from "../doc/document";
import { BoardModel } from "../model/board";
import {
  cameraBetween,
  easeInOut,
  flightMs,
  flyTo,
  glide,
  nodeScreenRect,
  screenToWorld,
  stopCamera,
  wheelZoom,
  worldToScreen,
  zoomBy,
} from "./camera";

afterEach(() => vi.unstubAllGlobals());

/** A manual animation clock: each step runs the queued frames at `time`. */
function frames() {
  let queue: FrameRequestCallback[] = [];
  let id = 0;
  vi.stubGlobal("requestAnimationFrame", (callback: FrameRequestCallback) => {
    queue.push(callback);
    return ++id;
  });
  vi.stubGlobal("cancelAnimationFrame", () => {
    queue = [];
  });
  return (time: number) => {
    const run = queue;
    queue = [];
    for (const callback of run) callback(time);
  };
}
const model = () => new BoardModel(createDocument(), new Map([[api.id, api as PartSpec]]));

it("eases camera flights in and out and interpolates zoom on a log scale", () => {
  expect(easeInOut(0)).toBe(0);
  expect(easeInOut(1)).toBeCloseTo(1, 6);
  expect(easeInOut(0.5)).toBeCloseTo(0.5, 2);
  expect(easeInOut(0.2)).toBeLessThan(0.2);
  expect(flightMs(0, 390)).toBe(300);
  const from = { x: 0, y: 0, zoom: 0.5 },
    to = { x: 100, y: 50, zoom: 2 };
  expect(cameraBetween(from, to, 0, 400, 300)).toEqual(from);
  const end = cameraBetween(from, to, 1, 400, 300);
  expect(end.x).toBeCloseTo(100, 6);
  expect(end.zoom).toBeCloseTo(2, 6);
  expect(cameraBetween(from, to, 0.5, 400, 300).zoom).toBeCloseTo(1, 6);
});

it("flies to a target and stops at once when input moves the camera", async () => {
  const step = frames(),
    board = model();
  const done = flyTo(board, { x: 200, y: 0, zoom: 1 }, { width: 400, height: 300, duration: 320 });
  step(0);
  step(160);
  const middle = board.camera.peek();
  expect(middle.x).toBeGreaterThan(0);
  expect(middle.x).toBeLessThan(200);
  step(400);
  await done;
  expect(board.camera.peek()).toEqual({ x: 200, y: 0, zoom: 1 });
  const interrupted = flyTo(board, { x: 0, y: 0, zoom: 1 }, { width: 400, height: 300 });
  step(500);
  // A pointer pan writes the camera directly: the flight ends where the input put it.
  board.camera.value = { x: 999, y: 0, zoom: 1 };
  step(520);
  await interrupted;
  expect(board.camera.peek().x).toBe(999);
  board.destroy();
});

it("glides a released pan with 0.94 decay per 16.7 ms and stops under 0.05 px per ms", async () => {
  const step = frames(),
    board = model();
  const done = glide(board, { x: 1, y: 0 });
  let time = 0;
  step(time);
  const first = board.camera.peek().x;
  expect(first).toBeCloseTo(16.7 * 0.94, 3);
  for (let i = 0; i < 200; i++) {
    time += 16.7;
    step(time);
  }
  await done;
  // The sum of a geometric glide: about v * 16.7 * 0.94 / (1 - 0.94), minus the cut-off tail.
  expect(board.camera.peek().x).toBeGreaterThan(200);
  expect(board.camera.peek().x).toBeLessThan(262);
  expect(glide(board, { x: 0.01, y: 0 })).toBeInstanceOf(Promise);
  board.destroy();
});

it("smooths wheel zoom toward a target and compounds repeated zoom presses", async () => {
  const step = frames(),
    board = model();
  wheelZoom(board, { x: 0, y: 0 }, 2);
  step(0);
  const partway = board.camera.peek().zoom;
  expect(partway).toBeGreaterThan(1);
  expect(partway).toBeLessThan(2);
  for (let time = 16; time < 1000; time += 16) step(time);
  expect(board.camera.peek().zoom).toBeCloseTo(2, 6);
  const a = zoomBy(board, 1.25, 400, 300);
  const b = zoomBy(board, 1.25, 400, 300);
  for (let time = 1000; time < 2000; time += 16) step(time);
  await Promise.all([a, b]);
  expect(board.camera.peek().zoom).toBeCloseTo(2 * 1.25 * 1.25, 6);
  stopCamera(board);
  board.destroy();
});

it("maps world points and part rects to board and viewport pixels", () => {
  const board = model();
  const id = board.addPart(api.id, { x: 40, y: 80 });
  board.camera.value = { x: 100, y: -20, zoom: 2 };
  const camera = board.camera.peek();
  expect(worldToScreen({ x: 40, y: 80 }, camera)).toEqual({ x: 180, y: 140 });
  expect(screenToWorld(worldToScreen({ x: 7, y: -3 }, camera), camera)).toEqual({ x: 7, y: -3 });
  expect(nodeScreenRect(board, id)).toEqual({ x: 180, y: 140, w: 288, h: 176 });
  const host = { getBoundingClientRect: () => ({ left: 30, top: 50 }) as DOMRect };
  expect(nodeScreenRect(board, id, host)).toEqual({ x: 210, y: 190, w: 288, h: 176 });
  expect(nodeScreenRect(board, "missing")).toBeNull();
  board.destroy();
});
