import type { PartSpec } from "@cogore/schema";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import client from "../../../content/catalog/parts/client.web.json";
import db from "../../../content/catalog/parts/db.postgres.json";
import api from "../../../content/catalog/parts/svc.api.fast.json";
import { createDocument, roots } from "../doc/document";
import type { Point } from "../doc/schema";
import { BoardModel, type LinkDrag } from "../model/board";
import { attachPointers, type PointerActions, type PointerOptions } from "./pointer";

type Listener = (event: never) => void;
/** A board element with only what pointer input reads. Board CSS px equal client px. */
class FakeHost {
  readonly style = { cursor: "" };
  readonly clientWidth = 1000;
  readonly clientHeight = 600;
  private readonly listeners = new Map<string, Listener[]>();
  addEventListener(type: string, listener: Listener) {
    this.listeners.set(type, [...(this.listeners.get(type) ?? []), listener]);
  }
  removeEventListener(type: string, listener: Listener) {
    this.listeners.set(
      type,
      (this.listeners.get(type) ?? []).filter((item) => item !== listener),
    );
  }
  getBoundingClientRect() {
    return { left: 0, top: 0 };
  }
  focus() {}
  setPointerCapture() {}
  emit(type: string, event: object) {
    for (const listener of this.listeners.get(type) ?? []) listener(event as never);
  }
}

const catalog = new Map([api, client, db].map((part) => [part.id, part as PartSpec]));
let model: BoardModel;
let host: FakeHost;
let ids: { users: string; service: string; store: string; link: string };
let calls: { connect: [string, string][]; tap: unknown[]; preview: unknown[]; context: number };
let detach: () => void;
const actions = (): PointerActions => ({
  preview: (value) => calls.preview.push(value),
  connect: (from, to) => {
    calls.connect.push([from, to]);
    model.connect(from, to);
  },
  context: () => calls.context++,
  tap: (target) => calls.tap.push(target),
});
function attach(options?: PointerOptions) {
  detach?.();
  detach = attachPointers(host as unknown as HTMLElement, model, actions(), options);
}

beforeEach(() => {
  vi.stubGlobal("window", { addEventListener() {}, removeEventListener() {} });
  vi.stubGlobal("document", {
    addEventListener() {},
    removeEventListener() {},
    documentElement: { dataset: {} },
  });
  model = new BoardModel(createDocument(), catalog);
  const users = model.addPart(client.id, { x: 0, y: 0 });
  const service = model.addPart(api.id, { x: 400, y: 0 });
  const store = model.addPart(db.id, { x: 800, y: 0 });
  const link = model.connect(users, service);
  model.scene.routes.set(link, [
    { x: 144, y: 40 },
    { x: 400, y: 40 },
  ]);
  model.select([]);
  ids = { users, service, store, link };
  calls = { connect: [], tap: [], preview: [], context: 0 };
  host = new FakeHost();
  attach();
});
afterEach(() => {
  detach();
  model.destroy();
  vi.unstubAllGlobals();
});

let pointerId = 1;
const event = (at: Point, extra: Record<string, unknown> = {}) => ({
  pointerId,
  pointerType: "mouse",
  button: 0,
  buttons: 1,
  clientX: at.x,
  clientY: at.y,
  shiftKey: false,
  ctrlKey: false,
  metaKey: false,
  isPrimary: true,
  preventDefault() {},
  ...extra,
});
function press(from: Point, path: Point[], extra: Record<string, unknown> = {}) {
  pointerId++;
  host.emit("pointerdown", event(from, extra));
  for (const at of path) host.emit("pointermove", event(at, extra));
  host.emit("pointerup", event(path.at(-1) ?? from, { ...extra, buttons: 0 }));
}

describe("pointer gestures", () => {
  it("draws a link from a pad column and connects on release over a target", () => {
    const seen: (LinkDrag | null)[] = [];
    const stop = model.linking.subscribe((value) => seen.push(value));
    let writes = 0;
    model.doc.on("update", () => writes++);
    pointerId++;
    host.emit("pointerdown", event({ x: 538, y: 50 }));
    host.emit("pointermove", event({ x: 650, y: 50 }));
    expect(model.linking.peek()?.source).toBe(ids.service);
    expect(model.linking.peek()?.side).toBe("right");
    expect(host.style.cursor).toBe("crosshair");
    host.emit("pointermove", event({ x: 850, y: 40 }));
    expect(model.linking.peek()?.target).toBe(ids.store);
    expect(writes).toBe(0);
    host.emit("pointerup", event({ x: 850, y: 40 }, { buttons: 0 }));
    expect(calls.connect).toEqual([[ids.service, ids.store]]);
    expect(writes).toBe(1);
    expect(model.linking.peek()).toBeNull();
    expect(seen.at(-2)?.end).toBe("connect");
    // A link drag never moves the part and never selects it.
    expect(model.scene.nodes.get(ids.service)).toMatchObject({ x: 400, y: 0 });
    expect(model.selection.peek().has(ids.service)).toBe(false);
    stop();
  });

  it("keeps the inspector closed until a touch drag ends", () => {
    pointerId++;
    const touch = { pointerType: "touch" };
    host.emit("pointerdown", event({ x: 472, y: 50 }, touch));
    host.emit("pointermove", event({ x: 520, y: 90 }, touch));
    expect(model.selection.peek().has(ids.service)).toBe(false);
    host.emit("pointerup", event({ x: 520, y: 90 }, { ...touch, buttons: 0 }));
    expect([...model.selection.peek()]).toEqual([ids.service]);
  });

  it("still moves a part by its body in one undo step", () => {
    press({ x: 472, y: 50 }, [
      { x: 480, y: 60 },
      { x: 512, y: 90 },
    ]);
    expect(calls.connect).toEqual([]);
    expect(calls.preview.some(Boolean)).toBe(true);
    expect(model.scene.nodes.get(ids.service)).toMatchObject({ x: 440, y: 40 });
    expect(model.selection.peek().has(ids.service)).toBe(true);
    model.undo();
    expect(model.scene.nodes.get(ids.service)).toMatchObject({ x: 400, y: 0 });
  });

  it("cancels on the empty board and refuses a part that cannot take the link", () => {
    const ends: string[] = [];
    const stop = model.linking.subscribe((value) => value?.end && ends.push(value.end));
    press({ x: 538, y: 50 }, [
      { x: 600, y: 200 },
      { x: 700, y: 400 },
    ]);
    // Users already calls the API, and Users takes no input.
    press({ x: 404, y: 50 }, [
      { x: 300, y: 50 },
      { x: 60, y: 40 },
    ]);
    expect(ends).toEqual(["cancel", "reject"]);
    expect(calls.connect).toEqual([]);
    expect(model.scene.links.size).toBe(1);
    stop();
  });

  it("selects a part on a tap in its pad column and a trace on a tap on the trace", () => {
    press({ x: 538, y: 50 }, []);
    expect([...model.selection.peek()]).toEqual([ids.service]);
    expect(calls.tap.at(-1)).toEqual({ node: ids.service });
    press({ x: 270, y: 42 }, []);
    expect([...model.selection.peek()]).toEqual([ids.link]);
    expect(calls.tap.at(-1)).toEqual({ link: ids.link });
    press({ x: 270, y: 300 }, []);
    expect(model.selection.peek().size).toBe(0);
    expect(calls.tap.at(-1)).toBeNull();
  });

  it("shows hover and cursors for a mouse, and none for touch", () => {
    const hover = (at: Point, extra: Record<string, unknown> = {}) =>
      host.emit("pointermove", event(at, { buttons: 0, ...extra }));
    hover({ x: 538, y: 50 });
    expect(model.hover.peek()).toEqual({ kind: "port", id: ids.service, side: "right" });
    expect(host.style.cursor).toBe("crosshair");
    hover({ x: 472, y: 50 });
    expect(model.hover.peek()).toEqual({ kind: "part", id: ids.service });
    expect(host.style.cursor).toBe("grab");
    hover({ x: 270, y: 42 });
    expect(model.hover.peek()).toEqual({ kind: "trace", id: ids.link });
    expect(host.style.cursor).toBe("pointer");
    host.emit("pointerleave", event({ x: -5, y: 0 }, { buttons: 0 }));
    expect(model.hover.peek()).toBeNull();
    expect(host.style.cursor).toBe("");
    hover({ x: 472, y: 50 }, { pointerType: "touch" });
    expect(model.hover.peek()).toBeNull();
  });

  it("keeps the selected part's handles as a touch target", () => {
    model.select([ids.service]);
    // The right handle sits 16 px outside the edge. A finger 20 px off its center still hits.
    press(
      { x: 560, y: 64 },
      [
        { x: 640, y: 64 },
        { x: 850, y: 40 },
      ],
      { pointerType: "touch" },
    );
    expect(calls.connect).toEqual([[ids.service, ids.store]]);
  });

  it("draws a link from the whole body of a locked part, and pans while editing is paused", () => {
    roots(model.doc).nodes.get(ids.store)?.set("locked", true);
    press({ x: 872, y: 50 }, [
      { x: 700, y: 50 },
      { x: 480, y: 40 },
    ]);
    expect(calls.connect).toEqual([[ids.service, ids.store]]);
    model.editingEnabled.value = false;
    const camera = model.camera.peek();
    press({ x: 472, y: 50 }, [
      { x: 480, y: 50 },
      { x: 520, y: 70 },
    ]);
    expect(model.camera.peek()).toMatchObject({ x: camera.x + 48, y: camera.y + 20 });
    expect(model.scene.nodes.get(ids.service)).toMatchObject({ x: 400, y: 0 });
  });

  it("opens the context menu on a long press, and that release is not a tap", () => {
    vi.useFakeTimers();
    try {
      const touch = { pointerType: "touch" };
      pointerId++;
      host.emit("pointerdown", event({ x: 472, y: 50 }, touch));
      vi.advanceTimersByTime(460);
      expect(calls.context).toBe(1);
      host.emit("pointerup", event({ x: 472, y: 50 }, { ...touch, buttons: 0 }));
      expect(calls.tap).toEqual([]);
      // On a pad column the long press wins over a later drag.
      pointerId++;
      host.emit("pointerdown", event({ x: 538, y: 50 }, touch));
      vi.advanceTimersByTime(460);
      host.emit("pointermove", event({ x: 650, y: 50 }, touch));
      host.emit("pointermove", event({ x: 850, y: 40 }, touch));
      expect(model.linking.peek()).toBeNull();
      host.emit("pointerup", event({ x: 850, y: 40 }, { ...touch, buttons: 0 }));
      expect(calls.context).toBe(2);
      expect(calls.connect).toEqual([]);
      expect(calls.tap).toEqual([]);
    } finally {
      vi.useRealTimers();
    }
  });

  it("does not draw links when the host turns drag to connect off", () => {
    attach({ connect: false });
    expect(model.linkHandles.peek()).toBe(false);
    press({ x: 538, y: 50 }, [
      { x: 650, y: 50 },
      { x: 850, y: 40 },
    ]);
    expect(calls.connect).toEqual([]);
    expect(model.scene.nodes.get(ids.service)).toMatchObject({ x: 712, y: -8 });
  });

  it("ends a link drag on Escape and on a second finger", () => {
    pointerId++;
    host.emit("pointerdown", event({ x: 538, y: 50 }));
    host.emit("pointermove", event({ x: 650, y: 50 }));
    host.emit("keydown", { code: "Escape", repeat: false, target: host });
    expect(model.linking.peek()).toBeNull();
    host.emit("pointermove", event({ x: 850, y: 40 }));
    host.emit("pointerup", event({ x: 850, y: 40 }, { buttons: 0 }));
    expect(calls.connect).toEqual([]);
    expect(model.linking.peek()).toBeNull();
    const touch = { pointerType: "touch" };
    pointerId++;
    host.emit("pointerdown", event({ x: 538, y: 50 }, touch));
    host.emit("pointermove", event({ x: 650, y: 50 }, touch));
    expect(model.linking.peek()).not.toBeNull();
    host.emit("pointerdown", event({ x: 200, y: 300 }, { ...touch, pointerId: 999 }));
    expect(model.linking.peek()).toBeNull();
    host.emit("pointerup", event({ x: 650, y: 50 }, { ...touch, buttons: 0 }));
    host.emit("pointerup", event({ x: 200, y: 300 }, { ...touch, pointerId: 999, buttons: 0 }));
    expect(calls.connect).toEqual([]);
  });
});

describe("wheel options", () => {
  const wheel = (extra: Record<string, unknown>) => {
    let prevented = false;
    host.emit("wheel", {
      clientX: 500,
      clientY: 300,
      deltaX: 0,
      deltaY: 100,
      deltaMode: 0,
      ctrlKey: false,
      shiftKey: false,
      preventDefault() {
        prevented = true;
      },
      ...extra,
    });
    return prevented;
  };

  it("pans with the wheel in pan mode and zooms on a pinch", () => {
    attach({ wheel: "pan" });
    const start = model.camera.peek();
    expect(wheel({})).toBe(true);
    expect(model.camera.peek()).toEqual({ ...start, y: start.y - 100 });
    wheel({ shiftKey: true });
    expect(model.camera.peek()).toEqual({ ...start, x: start.x - 100, y: start.y - 100 });
    wheel({ deltaY: -10.5, ctrlKey: true });
    expect(model.camera.peek().zoom).toBeGreaterThan(start.zoom);
  });

  it("leaves the wheel to the page in none mode", () => {
    attach({ wheel: "none" });
    const start = model.camera.peek();
    expect(wheel({})).toBe(false);
    expect(model.camera.peek()).toBe(start);
  });

  it("zooms with a mouse wheel by default and pans with a trackpad", () => {
    const frames: FrameRequestCallback[] = [];
    vi.stubGlobal("requestAnimationFrame", (callback: FrameRequestCallback) =>
      frames.push(callback),
    );
    vi.stubGlobal("cancelAnimationFrame", () => {});
    const start = model.camera.peek();
    expect(wheel({ deltaY: -100 })).toBe(true);
    for (let time = 0; time < 2000 && frames.length; time += 16) frames.shift()?.(time);
    expect(model.camera.peek().zoom).toBeGreaterThan(start.zoom);
    const zoomed = model.camera.peek();
    wheel({ deltaX: 3.5, deltaY: 12.25 });
    expect(model.camera.peek()).toEqual({ ...zoomed, x: zoomed.x - 3.5, y: zoomed.y - 12.25 });
  });
});
