import type { BoardSnapshot, PropertyValue } from "@cogore/schema";
import * as Y from "yjs";
import { assertBoardId, canonicalizeBoard } from "../canonical";
import { assertRegion, connectionPhysics } from "../physics";
import { assertBoardMap, assertPlacement, isZoneKind } from "../placement";
import {
  BOARD_SCHEMA_VERSION,
  type BoardDocRoots,
  type BoardDocumentSnapshot,
  type BoardFile,
  type BoardLinkSnapshot,
  type BoardMeta,
  type BoardNodeSnapshot,
  MAX_BOARD_LINKS,
  MAX_BOARD_NODES,
} from "./schema";

export const LOCAL = Symbol("local-board-command");
export const REPAIR = Symbol("board-integrity-repair");
export const IMPORT = Symbol("board-import");

export function roots(doc: Y.Doc): BoardDocRoots {
  return { meta: doc.getMap("meta"), nodes: doc.getMap("nodes"), links: doc.getMap("links") };
}

export function createId(): string {
  const alphabet = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
  let id = "";
  // Rejection sampling prevents a bias toward the first characters.
  while (id.length < 12) {
    for (const value of crypto.getRandomValues(new Uint8Array(16))) {
      if (value < 248 && id.length < 12) id += alphabet[value % 62];
    }
  }
  return id;
}

export function nodeRecord(input: BoardNodeSnapshot): Y.Map<unknown> {
  const record = new Y.Map<unknown>();
  for (const [key, value] of Object.entries(input)) {
    if (key === "label") record.set(key, new Y.Text(String(value)));
    else if (key === "props" || key === "portSides") {
      record.set(key, new Y.Map(Object.entries(value as Record<string, unknown>)));
    } else record.set(key, value);
  }
  return record;
}

export function linkRecord(input: BoardLinkSnapshot): Y.Map<unknown> {
  const record = new Y.Map<unknown>();
  for (const [key, value] of Object.entries(input)) {
    record.set(key, key === "label" ? new Y.Text(String(value)) : value);
  }
  return record;
}

export function createDocument(board?: BoardSnapshot, metadata: Partial<BoardMeta> = {}): Y.Doc {
  assertBoardMap(metadata.map);
  if (board) assertPlacement(board.parts ?? [], board.zones ?? []);
  for (const link of board?.connections ?? []) connectionPhysics(link);
  const doc = new Y.Doc();
  const { meta, nodes, links } = roots(doc);
  doc.transact(() => {
    const defaults: BoardMeta = {
      schema: board?.schema ?? BOARD_SCHEMA_VERSION,
      title: "Untitled board",
      levelId: null,
      stageId: null,
      seed: "1",
      createdAt: new Date().toISOString(),
      routing: "trace",
      catalogVersion: board?.catalogVersion ?? "1",
      priceTable: board?.priceTable ?? "2026-10",
      ...metadata,
    };
    for (const [key, value] of Object.entries(defaults)) meta.set(key, value);
    for (const [index, part] of [...(board?.zones ?? []), ...(board?.parts ?? [])].entries()) {
      const { id, ...fields } = part;
      nodes.set(
        id,
        nodeRecord({
          ...fields,
          kind: "w" in part ? "zone" : "part",
          z: String(index).padStart(8, "0"),
          label: "",
          v: 1,
        }),
      );
    }
    for (const { id, ...link } of board?.connections ?? [])
      links.set(id, linkRecord({ ...link, ...connectionPhysics(link) }));
  }, IMPORT);
  return doc;
}

export function documentSnapshot(doc: Y.Doc): BoardDocumentSnapshot {
  const { meta, nodes, links } = roots(doc);
  return { meta: meta.toJSON() as BoardMeta, nodes: nodes.toJSON(), links: links.toJSON() };
}

function simulationProps(props: Record<string, unknown>): Record<string, PropertyValue> {
  return Object.fromEntries(
    Object.entries(props).filter(
      ([key, value]) =>
        key === "lat" ||
        key === "lon" ||
        typeof value === "boolean" ||
        typeof value === "string" ||
        (typeof value === "number" && Number.isFinite(value)) ||
        (Array.isArray(value) && value.every((item) => typeof item === "string")),
    ),
  ) as Record<string, PropertyValue>;
}

export function simulationSnapshot(doc: Y.Doc): BoardSnapshot {
  const snapshot = documentSnapshot(doc);
  const board: BoardSnapshot = {
    schema: snapshot.meta.schema,
    catalogVersion: snapshot.meta.catalogVersion,
    priceTable: snapshot.meta.priceTable,
    parts: [],
    zones: [],
    connections: [],
  };
  for (const [id, node] of Object.entries(snapshot.nodes)) {
    if (node.kind === "part" || node.kind === "zone") assertRegion(node.props);
    const part = {
      id,
      type: node.type,
      x: node.x,
      y: node.y,
      parent: node.parent,
      props: simulationProps(node.props),
      locked: node.locked,
    };
    if (node.kind === "part") board.parts.push(part);
    if (node.kind === "zone" && isZoneKind(node.type)) {
      board.zones.push({
        ...part,
        type: node.type as BoardSnapshot["zones"][number]["type"],
        w: node.w ?? 0,
        h: node.h ?? 0,
      });
    }
  }
  for (const [id, link] of Object.entries(snapshot.links)) {
    connectionPhysics(link);
    if (snapshot.nodes[link.from.node] && snapshot.nodes[link.to.node])
      board.connections.push({ ...link, id });
  }
  return canonicalizeBoard(board);
}

export function exportDocument(doc: Y.Doc): BoardFile {
  const snapshot = documentSnapshot(doc);
  return { schema: snapshot.meta.schema, catalogVersion: snapshot.meta.catalogVersion, snapshot };
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}

/** Check structure before creating CRDT objects. Unknown fields remain intact. */
export function importDocument(value: unknown): Y.Doc {
  if (
    !isRecord(value) ||
    !Number.isInteger(value.schema) ||
    Number(value.schema) < 1 ||
    typeof value.catalogVersion !== "string" ||
    !isRecord(value.snapshot)
  )
    throw new TypeError("Invalid board file.");
  const snapshot = value.snapshot;
  if (
    !isRecord(snapshot.meta) ||
    snapshot.meta.schema !== value.schema ||
    snapshot.meta.catalogVersion !== value.catalogVersion ||
    !isRecord(snapshot.nodes) ||
    !isRecord(snapshot.links)
  )
    throw new TypeError("Invalid board data.");
  assertBoardMap(snapshot.meta.map);
  if (
    Object.keys(snapshot.nodes).length > MAX_BOARD_NODES ||
    Object.keys(snapshot.links).length > MAX_BOARD_LINKS
  )
    throw new RangeError("Board size limit exceeded.");
  const ids = new Set<string>();
  for (const [id, node] of Object.entries(snapshot.nodes)) {
    assertBoardId(id);
    ids.add(id);
    if (
      !isRecord(node) ||
      typeof node.type !== "string" ||
      typeof node.kind !== "string" ||
      !Number.isFinite(node.x) ||
      !Number.isFinite(node.y) ||
      !isRecord(node.props) ||
      typeof node.label !== "string" ||
      (node.parent !== null && typeof node.parent !== "string")
    )
      throw new TypeError("Invalid board node.");
    if (node.parent !== null) assertBoardId(node.parent);
  }
  for (const [id, link] of Object.entries(snapshot.links)) {
    assertBoardId(id);
    if (ids.has(id)) throw new TypeError("Duplicate board ID.");
    ids.add(id);
    if (
      !isRecord(link) ||
      !isRecord(link.from) ||
      !isRecord(link.to) ||
      typeof link.from.node !== "string" ||
      typeof link.from.port !== "string" ||
      typeof link.to.node !== "string" ||
      typeof link.to.port !== "string" ||
      typeof link.protocol !== "string"
    )
      throw new TypeError("Invalid board link.");
    assertBoardId(link.from.node);
    assertBoardId(link.to.node);
    connectionPhysics(link);
  }
  const placementNodes = Object.entries(snapshot.nodes).map(([id, node]) => ({
    ...(node as BoardNodeSnapshot),
    id,
  }));
  assertPlacement(
    placementNodes.filter((node) => node.kind === "part"),
    placementNodes.filter((node) => node.kind === "zone"),
  );
  const doc = new Y.Doc();
  const { meta, nodes, links } = roots(doc);
  const metadata = snapshot.meta,
    nodeData = snapshot.nodes,
    linkData = snapshot.links;
  doc.transact(() => {
    for (const [key, item] of Object.entries(metadata)) meta.set(key, item);
    for (const [id, node] of Object.entries(nodeData))
      nodes.set(id, nodeRecord(node as BoardNodeSnapshot));
    for (const [id, link] of Object.entries(linkData))
      links.set(
        id,
        linkRecord({
          ...(link as BoardLinkSnapshot),
          ...connectionPhysics(link as BoardLinkSnapshot),
        }),
      );
  }, IMPORT);
  return doc;
}
