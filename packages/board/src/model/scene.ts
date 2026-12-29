import { signal } from "@preact/signals-core";
import type * as Y from "yjs";
import { roots } from "../doc/document";
import type { BoardLinkSnapshot, BoardNodeSnapshot, Point } from "../doc/schema";

export type Rect = Point & { w: number; h: number };
export type SceneNode = BoardNodeSnapshot & { id: string; w: number; h: number };
const CELL = 256;

export function intersects(a: Rect, b: Rect): boolean {
  return a.x <= b.x + b.w && a.x + a.w >= b.x && a.y <= b.y + b.h && a.y + a.h >= b.y;
}

function cells(rect: Rect): string[] {
  const result: string[] = [];
  for (let x = Math.floor(rect.x / CELL); x <= Math.floor((rect.x + rect.w) / CELL); x++) {
    for (let y = Math.floor(rect.y / CELL); y <= Math.floor((rect.y + rect.h) / CELL); y++)
      result.push(`${x}:${y}`);
  }
  return result;
}

export class SceneIndex {
  readonly nodes = new Map<string, SceneNode>();
  readonly links = new Map<string, BoardLinkSnapshot>();
  readonly adjacency = new Map<string, Set<string>>();
  readonly children = new Map<string | null, Set<string>>();
  readonly routes = new Map<string, Point[]>();
  readonly revision = signal(0);
  private readonly grid = new Map<string, Set<string>>();
  private readonly removeObservers: Array<() => void> = [];

  constructor(doc: Y.Doc) {
    const { nodes, links } = roots(doc);
    for (const [id, record] of nodes) this.putNode(id, record.toJSON() as BoardNodeSnapshot);
    for (const [id, record] of links) this.putLink(id, record.toJSON() as BoardLinkSnapshot);
    const observeNodes = (events: Y.YEvent<Y.AbstractType<unknown>>[]) => {
      const changed = new Set<string>();
      for (const event of events) {
        if (event.path.length) changed.add(String(event.path[0]));
        else for (const key of event.changes.keys.keys()) changed.add(key);
      }
      for (const id of changed) {
        this.removeNode(id);
        const record = nodes.get(id);
        if (record) this.putNode(id, record.toJSON() as BoardNodeSnapshot);
        for (const linkId of this.adjacency.get(id) ?? []) this.routes.delete(linkId);
      }
      this.revision.value++;
    };
    const observeLinks = (events: Y.YEvent<Y.AbstractType<unknown>>[]) => {
      const changed = new Set<string>();
      for (const event of events) {
        if (event.path.length) changed.add(String(event.path[0]));
        else for (const key of event.changes.keys.keys()) changed.add(key);
      }
      for (const id of changed) {
        this.removeLink(id);
        const record = links.get(id);
        if (record) this.putLink(id, record.toJSON() as BoardLinkSnapshot);
      }
      this.revision.value++;
    };
    nodes.observeDeep(observeNodes);
    links.observeDeep(observeLinks);
    this.removeObservers.push(
      () => nodes.unobserveDeep(observeNodes),
      () => links.unobserveDeep(observeLinks),
    );
  }

  private putNode(id: string, value: BoardNodeSnapshot): void {
    const node: SceneNode = { ...value, id, w: value.w ?? 144, h: value.h ?? 88 };
    // Remote input is validated on the server. This also bounds the local index.
    if (
      ![node.x, node.y, node.w, node.h].every(Number.isFinite) ||
      node.w < 0 ||
      node.h < 0 ||
      node.w > 100_000 ||
      node.h > 100_000
    )
      return;
    this.nodes.set(id, node);
    for (const key of cells(node)) {
      const bucket = this.grid.get(key) ?? new Set();
      bucket.add(id);
      this.grid.set(key, bucket);
    }
    const children = this.children.get(node.parent) ?? new Set();
    children.add(id);
    this.children.set(node.parent, children);
  }

  private removeNode(id: string): void {
    const old = this.nodes.get(id);
    if (!old) return;
    for (const key of cells(old)) {
      const bucket = this.grid.get(key);
      bucket?.delete(id);
      if (bucket?.size === 0) this.grid.delete(key);
    }
    this.children.get(old.parent)?.delete(id);
    this.nodes.delete(id);
  }

  private putLink(id: string, value: BoardLinkSnapshot): void {
    this.links.set(id, value);
    for (const endpoint of [value.from, value.to]) {
      const ids = this.adjacency.get(endpoint.node) ?? new Set();
      ids.add(id);
      this.adjacency.set(endpoint.node, ids);
    }
  }

  private removeLink(id: string): void {
    const old = this.links.get(id);
    if (old)
      for (const endpoint of [old.from, old.to]) this.adjacency.get(endpoint.node)?.delete(id);
    this.links.delete(id);
    this.routes.delete(id);
  }

  query(rect: Rect): SceneNode[] {
    const ids = new Set<string>();
    for (const key of cells(rect)) for (const id of this.grid.get(key) ?? []) ids.add(id);
    return [...ids]
      .flatMap((id) => {
        const node = this.nodes.get(id);
        return node && intersects(rect, node) ? [node] : [];
      })
      .sort((a, b) => (a.z < b.z ? -1 : a.z > b.z ? 1 : a.id < b.id ? -1 : 1));
  }

  hit(point: Point, tolerance = 0): SceneNode | undefined {
    const hits = this.query({
      x: point.x - tolerance,
      y: point.y - tolerance,
      w: tolerance * 2,
      h: tolerance * 2,
    });
    return hits.reverse().find((node) => node.kind !== "zone") ?? hits[0];
  }

  descendants(id: string): string[] {
    const found = new Set<string>();
    const pending = [...(this.children.get(id) ?? [])];
    while (pending.length) {
      const current = pending.pop();
      if (!current || found.has(current) || current === id) continue;
      found.add(current);
      pending.push(...(this.children.get(current) ?? []));
    }
    return [...found];
  }

  bounds(ids: Iterable<string> = this.nodes.keys()): Rect | null {
    const nodes = [...ids].flatMap((id) =>
      this.nodes.has(id) ? [this.nodes.get(id) as SceneNode] : [],
    );
    if (!nodes.length) return null;
    const x = Math.min(...nodes.map((node) => node.x)),
      y = Math.min(...nodes.map((node) => node.y));
    return {
      x,
      y,
      w: Math.max(...nodes.map((node) => node.x + node.w)) - x,
      h: Math.max(...nodes.map((node) => node.y + node.h)) - y,
    };
  }

  destroy(): void {
    for (const remove of this.removeObservers) remove();
  }
}
