import type { Point } from "../doc/schema";
import type { BoardHover, BoardModel, Camera, PadSide } from "../model/board";
import { glide, screenToWorld, stopCamera, wheelZoom, zoomAt } from "./camera";
import {
  canMove,
  handleShown,
  hoverAt,
  type LinkGesture,
  linkGesture,
  type PointerKind,
  pointerKind,
  portAt,
  sameHover,
  traceAt,
} from "./connect";

interface PointerState {
  start: Point;
  last: Point;
  time: number;
  type: string;
  /** The part, note or zone that a drag moves. Null pans. */
  node: string | null;
  /** Selection stays put during a drag so opening an inspector cannot change the camera. */
  moving: ReadonlySet<string>;
  moved: boolean;
  camera: Camera;
  /** Recent positions for the release velocity of a pan. */
  trail: { x: number; y: number; t: number }[];
  /** A press on a pad column or connect handle. A drag draws a link from it. */
  port: { id: string; side: PadSide } | null;
  link: LinkGesture | null;
  /** A part that a tap selects. It is not selected on press, so a drag keeps the selection. */
  tapNode: string | null;
  /** The trace under the press. A tap selects it. */
  trace: string | null;
  /** Escape or a long press ended this gesture. Later moves and the release do nothing. */
  done: boolean;
  /** A long press opened the context menu. The release is not a tap. */
  held: boolean;
}
export interface PointerActions {
  preview(value: { ids: ReadonlySet<string>; dx: number; dy: number } | undefined): void;
  connect(from: string, to: string): void;
  context(point: Point, node: string | null): void;
  place?(point: Point): boolean;
  /**
   * A press and release with no drag, after the selection changed. `target` is the part or
   * trace under it, or null for the empty board. `screen` is in CSS px of the board.
   */
  tap?(target: { node: string } | { link: string } | null, screen: Point): void;
}
/** What a wheel or a two-finger trackpad scroll does over the board. */
export type WheelMode = "zoom" | "pan" | "none";
export interface PointerOptions {
  /**
   * "zoom" (default): the wheel zooms at the cursor and a trackpad pans.
   * "pan": the wheel and trackpad pan, and a pinch (Ctrl + wheel) zooms.
   * "none": the board ignores wheel events, so the page can scroll.
   */
  wheel?: WheelMode;
  /** Drag from a pad column or connect handle to draw a link. Default true. */
  connect?: boolean;
}

export function attachPointers(
  host: HTMLElement,
  model: BoardModel,
  actions: PointerActions,
  options: PointerOptions = {},
): () => void {
  const pointers = new Map<number, PointerState>();
  const wheelMode = options.wheel ?? "zoom";
  const connectOn = options.connect !== false;
  let space = false,
    longPress: ReturnType<typeof setTimeout> | undefined,
    penUntil = 0,
    cursor = "";
  let pinch: { distance: number; midpoint: Point; camera: Camera } | null = null;
  model.linkHandles.value = connectOn;
  const point = (event: { clientX: number; clientY: number }) => {
    const rect = host.getBoundingClientRect();
    return { x: event.clientX - rect.left, y: event.clientY - rect.top };
  };
  const world = (screen: Point) => screenToWorld(screen, model.camera.peek());
  const setCursor = (value: string) => {
    if (value === cursor) return;
    cursor = value;
    host.style.cursor = value;
  };
  const setHover = (value: BoardHover | null) => {
    if (!sameHover(model.hover.peek(), value)) model.hover.value = value;
  };
  /** A locked part draws a link from its whole body, since a drag cannot move it. */
  const bodyLinks = (id: string) =>
    connectOn &&
    model.canEditLinks &&
    model.scene.nodes.get(id)?.kind === "part" &&
    !canMove(model, id);
  const cursorFor = (hover: BoardHover | null) => {
    if (space || model.tool.peek() === "hand") return "grab";
    if (!hover) return "";
    if (hover.kind === "port") return "crosshair";
    if (hover.kind === "trace" || model.tool.peek() === "connect") return "pointer";
    if (canMove(model, hover.id)) return "grab";
    return bodyLinks(hover.id) ? "crosshair" : "pointer";
  };
  const refreshHover = (event: { clientX: number; clientY: number; pointerType: string }) => {
    if (pointers.size) return;
    if (event.pointerType === "touch") {
      setHover(null);
      setCursor("");
      return;
    }
    const kind = pointerKind(event.pointerType);
    const next =
      space || model.tool.peek() === "hand"
        ? null
        : hoverAt(model, world(point(event)), kind, connectOn && model.canEditLinks, (id, side) =>
            handleShown(model, id, side),
          );
    setHover(next);
    setCursor(cursorFor(next));
  };
  const clearLongPress = () => {
    if (longPress) clearTimeout(longPress);
    longPress = undefined;
  };
  const endLinks = () => {
    for (const state of pointers.values()) {
      state.link?.cancel();
      state.link = null;
      state.port = null;
    }
  };
  const down = (event: PointerEvent) => {
    if (event.button === 2 || (event.ctrlKey && navigator.platform.includes("Mac"))) return;
    if (event.pointerType === "pen") penUntil = performance.now() + 500;
    if (event.pointerType === "touch" && performance.now() < penUntil) return;
    // Any touch on the board ends a camera flight or glide at once.
    stopCamera(model);
    const start = point(event),
      at = world(start);
    if (actions.place?.(at)) return;
    const kind: PointerKind = pointerKind(event.pointerType);
    const hit = model.scene.hit(
      at,
      (event.pointerType === "touch" ? 20 : 6) / model.camera.peek().zoom,
    );
    if (model.tool.peek() === "connect" && hit) {
      const from = [...model.selection.peek()][0];
      if (from && from !== hit.id) actions.connect(from, hit.id);
      else model.select([hit.id]);
      return;
    }
    host.focus({ preventScroll: true });
    host.setPointerCapture(event.pointerId);
    const panning = event.button === 1 || space || model.tool.peek() === "hand";
    let node = panning ? null : (hit?.id ?? null);
    let port: PointerState["port"] = null,
      tapNode: string | null = null;
    if (!panning && !pointers.size && connectOn && model.canEditLinks)
      port = portAt(model, at, kind, (id, side) => handleShown(model, id, side));
    if (port) {
      tapNode = port.id;
      node = null;
    } else if (node && !canMove(model, node)) {
      // A part that cannot move: a drag pans, or draws a link from a locked part.
      tapNode = node;
      if (bodyLinks(node) && hit) {
        port = { id: node, side: at.x < hit.x + hit.w / 2 ? "left" : "right" };
      }
      node = null;
    }
    const trace = panning || port || (hit && hit.kind !== "zone") ? null : traceAt(model, at, kind);
    const selected = model.selection.peek();
    const moving =
      node && !selected.has(node)
        ? new Set(event.shiftKey ? [...selected, node] : [node])
        : selected;
    setHover(null);
    pointers.set(event.pointerId, {
      start,
      last: start,
      time: performance.now(),
      type: event.pointerType,
      node,
      moving,
      moved: false,
      camera: { ...model.camera.peek() },
      trail: [{ ...start, t: performance.now() }],
      port,
      link: null,
      tapNode,
      trace,
      done: false,
      held: false,
    });
    if (pointers.size === 2) {
      clearLongPress();
      endLinks();
      actions.preview(undefined);
      const pair = [...pointers.values()],
        a = pair[0]?.last,
        b = pair[1]?.last;
      if (a && b)
        pinch = {
          distance: Math.hypot(a.x - b.x, a.y - b.y),
          midpoint: { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 },
          camera: { ...model.camera.peek() },
        };
      return;
    }
    if (event.pointerType === "touch")
      longPress = setTimeout(() => {
        // A long press on a pad column opens the context menu instead of a link.
        const state = pointers.get(event.pointerId);
        if (state) state.held = true;
        if (state?.port) state.done = true;
        actions.context(at, node ?? tapNode);
        longPress = undefined;
      }, 450);
    event.preventDefault();
  };
  const move = (event: PointerEvent) => {
    const state = pointers.get(event.pointerId);
    if (!state) {
      if (event.buttons === 0) refreshHover(event);
      return;
    }
    if (state.done) return;
    state.last = point(event);
    const now = performance.now();
    state.trail.push({ ...state.last, t: now });
    while (state.trail.length > 2 && now - (state.trail[0]?.t ?? now) > 100) state.trail.shift();
    if (pinch && pointers.size >= 2) {
      const pair = [...pointers.values()],
        a = pair[0]?.last,
        b = pair[1]?.last;
      if (!a || !b) return;
      const midpoint = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
      const camera = zoomAt(
        pinch.camera,
        pinch.midpoint,
        (pinch.camera.zoom * Math.hypot(a.x - b.x, a.y - b.y)) / Math.max(pinch.distance, 1),
      );
      model.camera.value = {
        ...camera,
        x: camera.x + midpoint.x - pinch.midpoint.x,
        y: camera.y + midpoint.y - pinch.midpoint.y,
      };
      for (const pointer of pointers.values()) pointer.moved = true;
      return;
    }
    const dx = state.last.x - state.start.x,
      dy = state.last.y - state.start.y;
    if (!state.moved && Math.hypot(dx, dy) < (state.type === "touch" ? 8 : 3)) return;
    if (!state.moved && !space && (state.port || state.node)) model.gesture("lift");
    state.moved = true;
    clearLongPress();
    if (state.port && !space) {
      state.link ??= linkGesture(
        model,
        state.port.id,
        state.port.side,
        world(state.start),
        actions.connect,
        pointerKind(state.type),
      );
      const value = state.link.move(world(state.last));
      setCursor(value.target && !value.targets.has(value.target) ? "not-allowed" : "crosshair");
      return;
    }
    setCursor("grabbing");
    if (state.node && !space) {
      const ratio = state.camera.zoom;
      actions.preview({
        ids: state.moving,
        dx: event.shiftKey && Math.abs(dx) < Math.abs(dy) ? 0 : dx / ratio,
        dy: event.shiftKey && Math.abs(dy) < Math.abs(dx) ? 0 : dy / ratio,
      });
    } else model.camera.value = { ...state.camera, x: state.camera.x + dx, y: state.camera.y + dy };
  };
  const up = (event: PointerEvent) => {
    const state = pointers.get(event.pointerId);
    if (!state) return;
    clearLongPress();
    pointers.delete(event.pointerId);
    if (pinch) {
      if (!pointers.size) pinch = null;
      actions.preview(undefined);
      return;
    }
    if (state.done) {
      // Nothing more: the gesture ended early.
    } else if (state.link) {
      state.link.drop(world(state.last));
      state.link = null;
    } else if (state.moved && state.node && !space) {
      const dx = (state.last.x - state.start.x) / state.camera.zoom,
        dy = (state.last.y - state.start.y) / state.camera.zoom;
      model.drop(
        state.moving,
        event.shiftKey && Math.abs(dx) < Math.abs(dy) ? 0 : dx,
        event.shiftKey && Math.abs(dy) < Math.abs(dx) ? 0 : dy,
        !(event.metaKey || event.ctrlKey),
      );
      model.select([...state.moving]);
    } else if (state.moved) {
      // A released pan keeps its speed and glides to a stop.
      const first = state.trail[0],
        last = state.trail.at(-1);
      const elapsed = first && last ? last.t - first.t : 0;
      if (first && last && elapsed > 8 && performance.now() - last.t < 60)
        void glide(model, { x: (last.x - first.x) / elapsed, y: (last.y - first.y) / elapsed });
    } else if (state.held) {
      // The context menu owns the selection. A held empty board still clears it, as before.
      if (!state.node && !state.tapNode) model.select([]);
    } else {
      const tapped = state.tapNode ?? state.node;
      if (state.tapNode) {
        const selection = model.selection.peek();
        if (!event.shiftKey) model.select([state.tapNode]);
        else if (!selection.has(state.tapNode)) model.select([...selection, state.tapNode]);
      } else if (state.node) model.select([...state.moving]);
      else model.select(state.trace ? [state.trace] : []);
      if (tapped || state.trace) model.gesture("pick");
      actions.tap?.(
        tapped ? { node: tapped } : state.trace ? { link: state.trace } : null,
        state.last,
      );
    }
    actions.preview(undefined);
    setCursor("");
    refreshHover(event);
  };
  const cancel = (event: PointerEvent) => {
    clearLongPress();
    pointers.get(event.pointerId)?.link?.cancel();
    pointers.delete(event.pointerId);
    pinch = null;
    actions.preview(undefined);
    setCursor("");
  };
  const leave = (event: PointerEvent) => {
    if (pointers.has(event.pointerId)) return;
    setHover(null);
    setCursor(space ? "grab" : "");
  };
  const wheel = (event: WheelEvent) => {
    if (wheelMode === "none") return;
    event.preventDefault();
    const mouseWheel =
      event.deltaMode !== 0 ||
      (event.deltaX === 0 && Math.abs(event.deltaY) >= 100 && Number.isInteger(event.deltaY));
    if (mouseWheel && (wheelMode === "zoom" || event.ctrlKey)) {
      // Coarse wheel steps zoom toward a target; the camera follows it smoothly.
      const delta = event.deltaMode === 1 ? event.deltaY * 33 : event.deltaY;
      wheelZoom(model, point(event), Math.exp(-delta * 0.002));
      return;
    }
    // Trackpad pinch and pan events are already smooth and continuous.
    stopCamera(model);
    const camera = model.camera.peek();
    if (event.ctrlKey) {
      model.camera.value = zoomAt(
        camera,
        point(event),
        camera.zoom * Math.exp(-event.deltaY * 0.01),
      );
      return;
    }
    const scale = event.deltaMode === 1 ? 33 : event.deltaMode === 2 ? host.clientHeight : 1;
    // A plain mouse wheel pans vertically; Shift turns it sideways.
    const sideways = mouseWheel && event.shiftKey && event.deltaX === 0;
    model.camera.value = {
      ...camera,
      x: camera.x - (sideways ? event.deltaY : event.deltaX) * scale,
      y: camera.y - (sideways ? 0 : event.deltaY) * scale,
    };
  };
  const keydown = (event: KeyboardEvent) => {
    if (event.code === "Space" && event.target === host) {
      space = true;
      if (!pointers.size) setCursor("grab");
    }
    if (event.code === "Escape") {
      // Escape ends a link drag at once and leaves the drop unmade.
      for (const state of pointers.values())
        if (state.link) {
          state.link.cancel();
          state.link = null;
          state.done = true;
          setCursor("");
        }
    }
    if (!event.repeat) stopCamera(model);
  };
  const keyup = (event: KeyboardEvent) => {
    if (event.code === "Space") {
      space = false;
      if (!pointers.size && cursor === "grab") setCursor("");
    }
  };
  const reset = () => {
    space = false;
    endLinks();
    pointers.clear();
    pinch = null;
    clearLongPress();
    actions.preview(undefined);
    setHover(null);
    setCursor("");
  };
  const context = (event: MouseEvent) => {
    event.preventDefault();
    const at = world(point(event));
    actions.context(at, model.scene.hit(at)?.id ?? null);
  };
  host.addEventListener("pointerdown", down);
  host.addEventListener("pointermove", move);
  host.addEventListener("pointerup", up);
  host.addEventListener("pointercancel", cancel);
  host.addEventListener("pointerleave", leave);
  host.addEventListener("wheel", wheel, { passive: false });
  host.addEventListener("contextmenu", context);
  host.addEventListener("keydown", keydown);
  window.addEventListener("keyup", keyup);
  window.addEventListener("blur", reset);
  document.addEventListener("visibilitychange", reset);
  return () => {
    reset();
    model.linkHandles.value = false;
    host.style.cursor = "";
    host.removeEventListener("pointerdown", down);
    host.removeEventListener("pointermove", move);
    host.removeEventListener("pointerup", up);
    host.removeEventListener("pointercancel", cancel);
    host.removeEventListener("pointerleave", leave);
    host.removeEventListener("wheel", wheel);
    host.removeEventListener("contextmenu", context);
    host.removeEventListener("keydown", keydown);
    window.removeEventListener("keyup", keyup);
    window.removeEventListener("blur", reset);
    document.removeEventListener("visibilitychange", reset);
  };
}
