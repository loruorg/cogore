import type { Point } from "../doc/schema";
import type { BoardModel } from "../model/board";
import { linkPorts } from "../route/ports";
import { previewRoute } from "../route/router";
import { screenToWorld } from "./camera";

export { type PlacementTarget, type PlacementTrace, placementFromTraces } from "./placement-target";

import { type PlacementTarget, type PlacementTrace, placementFromTraces } from "./placement-target";

/** Only current traces that accept this part can receive a drop. */
export function* placementTraces(model: BoardModel, type?: string): Iterable<PlacementTrace> {
  for (const [id, link] of model.scene.links) {
    if (link.cut || (type && !model.canSplice(type, id))) continue;
    const ports = linkPorts(model.scene, id);
    if (ports)
      yield { id, points: model.scene.routes.get(id) ?? previewRoute(ports.from, ports.to) };
  }
}

/** The tolerance is in CSS pixels at every camera scale. */
export function placementTarget(
  model: BoardModel,
  type: string,
  world: Point,
  tolerancePx = 20,
): PlacementTarget {
  return placementFromTraces(
    type,
    world,
    model.camera.peek().zoom,
    placementTraces(model),
    tolerancePx,
    (id) => model.canSplice(type, id),
  );
}

export function placePart(model: BoardModel, target: PlacementTarget): string {
  if (target.linkId) return model.splice(target.type, target.linkId, target.point);
  const hosts = [...model.scene.nodes.values()].filter((node) => node.type === "zone.host");
  const behaviour = model.catalog.get(target.type)?.behaviour;
  return model.addPart(
    target.type,
    target.point,
    behaviour !== "zone" && behaviour !== "client"
      ? hosts.length === 1
        ? (hosts[0]?.id ?? null)
        : model.hostAt({ x: target.point.x + 72, y: target.point.y + 44 })
      : null,
  );
}

/** Pointer positions are relative to the board. No document state changes until drop. */
export function placementGesture(
  model: BoardModel,
  type: string,
  preview: (target: PlacementTarget | undefined) => void,
  commit: (target: PlacementTarget) => void = (target) => {
    placePart(model, target);
  },
) {
  let active = true;
  return {
    move(screen: Point) {
      if (active) preview(placementTarget(model, type, screenToWorld(screen, model.camera.peek())));
    },
    drop(screen: Point) {
      if (!active) return;
      active = false;
      preview(undefined);
      commit(placementTarget(model, type, screenToWorld(screen, model.camera.peek())));
    },
    cancel() {
      active = false;
      preview(undefined);
    },
  };
}

/** A short press keeps the button's native click. A drag commits only inside the board. */
export function beginTrayDrag(
  event: PointerEvent,
  host: HTMLElement,
  model: BoardModel,
  type: string,
  actions: {
    start(): void;
    preview(target: PlacementTarget | undefined): void;
    commit(target: PlacementTarget): void;
    end(): void;
  },
): () => void {
  if (event.button !== 0 || !event.isPrimary) return () => {};
  let moved = false;
  const gesture = placementGesture(model, type, actions.preview, actions.commit);
  const screen = (event: PointerEvent) => {
    const rect = host.getBoundingClientRect();
    return { x: event.clientX - rect.left, y: event.clientY - rect.top };
  };
  const move = (next: PointerEvent) => {
    if (next.pointerId !== event.pointerId) return;
    if (!moved && Math.hypot(next.clientX - event.clientX, next.clientY - event.clientY) < 6)
      return;
    if (!moved) {
      moved = true;
      actions.start();
    }
    next.preventDefault();
    gesture.move(screen(next));
  };
  const remove = () => {
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", up);
    window.removeEventListener("pointercancel", cancel);
    window.removeEventListener("blur", cancel);
  };
  const cancel = () => {
    remove();
    gesture.cancel();
    if (moved) actions.end();
  };
  const up = (next: PointerEvent) => {
    if (next.pointerId !== event.pointerId) return;
    remove();
    if (!moved) return;
    const point = screen(next);
    try {
      if (
        point.x >= 0 &&
        point.y >= 0 &&
        point.x <= host.clientWidth &&
        point.y <= host.clientHeight
      )
        gesture.drop(point);
      else gesture.cancel();
    } finally {
      actions.end();
    }
    const stopClick = (click: MouseEvent) => {
      click.preventDefault();
      click.stopImmediatePropagation();
    };
    window.addEventListener("click", stopClick, { capture: true, once: true });
    setTimeout(() => window.removeEventListener("click", stopClick, true), 0);
  };
  window.addEventListener("pointermove", move, { passive: false });
  window.addEventListener("pointerup", up);
  window.addEventListener("pointercancel", cancel);
  window.addEventListener("blur", cancel);
  return cancel;
}
