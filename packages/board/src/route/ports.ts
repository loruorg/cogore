import type { Point, PortSide } from "../doc/schema";
import type { SceneIndex, SceneNode } from "../model/scene";

type LinkPorts = { from: Point; to: Point; fromSide: PortSide; toSide: PortSide };
const portCache = new WeakMap<
  SceneIndex,
  { revision: number; links: Map<string, LinkPorts | null> }
>();

export function facingSide(from: SceneNode, to: SceneNode, previous?: PortSide): PortSide {
  const dx = to.x + to.w / 2 - from.x - from.w / 2,
    dy = to.y + to.h / 2 - from.y - from.h / 2;
  if (
    previous &&
    ((previous === "left" && dx < 0) || (previous === "right" && dx >= 0)) &&
    Math.abs(dx) * 1.15 >= Math.abs(dy)
  )
    return previous;
  if (
    previous &&
    ((previous === "top" && dy < 0) || (previous === "bottom" && dy >= 0)) &&
    Math.abs(dy) * 1.15 >= Math.abs(dx)
  )
    return previous;
  return Math.abs(dx) >= Math.abs(dy) ? (dx >= 0 ? "right" : "left") : dy >= 0 ? "bottom" : "top";
}

export function portPoint(node: SceneNode, side: PortSide, index = 0, count = 1): Point {
  const fraction = (index + 1) / (count + 1);
  // Grid snapping keeps worker routes octilinear at the package pad.
  const acrossX = Math.round((node.x + node.w * fraction) / 8) * 8;
  const acrossY = Math.round((node.y + node.h * fraction) / 8) * 8;
  switch (side) {
    case "left":
      return { x: node.x, y: acrossY };
    case "right":
      return { x: node.x + node.w, y: acrossY };
    case "top":
      return { x: acrossX, y: node.y };
    case "bottom":
      return { x: acrossX, y: node.y + node.h };
  }
}

export function linkPorts(scene: SceneIndex, id: string): LinkPorts | null {
  const revision = scene.revision.peek();
  let cache = portCache.get(scene);
  if (!cache || cache.revision !== revision) {
    cache = { revision, links: new Map() };
    portCache.set(scene, cache);
  }
  if (cache.links.has(id)) return cache.links.get(id) ?? null;
  const ports = computeLinkPorts(scene, id);
  cache.links.set(id, ports);
  return ports;
}

function computeLinkPorts(scene: SceneIndex, id: string): LinkPorts | null {
  const link = scene.links.get(id);
  if (!link) return null;
  const from = scene.nodes.get(link.from.node),
    to = scene.nodes.get(link.to.node);
  if (!from || !to) return null;
  const fromSide = from.portSides?.[link.from.port] ?? facingSide(from, to);
  const toSide = to.portSides?.[link.to.port] ?? facingSide(to, from);
  const position = (node: SceneNode, side: PortSide) => {
    const neighbors = [...(scene.adjacency.get(node.id) ?? [])]
      .flatMap((linkId) => {
        const value = scene.links.get(linkId);
        if (!value) return [];
        const endpoint = value.from.node === node.id ? value.to : value.from;
        const remote = scene.nodes.get(endpoint.node);
        if (!remote) return [];
        const ownPort = value.from.node === node.id ? value.from.port : value.to.port;
        if ((node.portSides?.[ownPort] ?? facingSide(node, remote)) !== side) return [];
        return [{ id: linkId, angle: side === "left" || side === "right" ? remote.y : remote.x }];
      })
      .sort((a, b) => a.angle - b.angle || (a.id < b.id ? -1 : 1));
    return portPoint(
      node,
      side,
      neighbors.findIndex((link) => link.id === id),
      neighbors.length,
    );
  };
  return { from: position(from, fromSide), to: position(to, toSide), fromSide, toSide };
}
