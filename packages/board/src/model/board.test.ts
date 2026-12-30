import type { PartSpec } from "@cogore/schema";
import { describe, expect, it } from "vitest";
import * as Y from "yjs";
import cache from "../../../content/catalog/parts/cache.redis.json";
import db from "../../../content/catalog/parts/db.postgres.json";
import host from "../../../content/catalog/parts/host.vps.2-8.json";
import api from "../../../content/catalog/parts/svc.api.fast.json";
import {
  createDocument,
  documentSnapshot,
  exportDocument,
  importDocument,
  nodeRecord,
  roots,
  simulationSnapshot,
} from "../doc/document";
import { repairDocument } from "../doc/integrity";
import { BoardModel } from "./board";

function present<T>(value: T | undefined): T {
  if (value === undefined) throw new Error("Incomplete test fixture.");
  return value;
}

const catalog = new Map([api, cache, db, host].map((part) => [part.id, part as PartSpec]));
function board() {
  return new BoardModel(createDocument(), catalog);
}

describe("board commands", () => {
  it("moves the assignment with the part and undoes both together", () => {
    const model = board();
    const left = model.addPart(host.id, { x: 0, y: 0 });
    const right = model.addPart(host.id, { x: 400, y: 0 });
    const part = model.addPart(db.id, { x: 40, y: 80 }, left);
    model.drop([part], 400, 0);
    expect(simulationSnapshot(model.doc).parts[0]).toMatchObject({ x: 440, parent: right });
    model.undo();
    expect(simulationSnapshot(model.doc).parts[0]).toMatchObject({ x: 40, parent: left });
    model.moveToHost(part, right);
    expect(simulationSnapshot(model.doc).parts[0]?.parent).toBe(right);
    model.undo();
    expect(simulationSnapshot(model.doc).parts[0]).toMatchObject({ x: 40, parent: left });
    model.destroy();
  });

  it("reports completed local acts, history as history, and never loading", () => {
    const events: string[] = [];
    const model = new BoardModel(createDocument(), catalog, undefined, (action) =>
      events.push(action),
    );
    const a = model.addPart(api.id, { x: 0, y: 0 });
    const b = model.addPart(db.id, { x: 400, y: 0 });
    const link = model.connect(a, b);
    model.cut([link]);
    model.cut([link]);
    model.undo();
    model.undo();
    model.splice(cache.id, link, { x: 208, y: 0 });
    model.importFile(exportDocument(model.doc));
    expect(events).toEqual(["land", "land", "connect", "cut", "undo", "undo", "land"]);
    model.destroy();
  });

  it("creates an editable host zone with its capacity and price", () => {
    const model = board();
    const id = model.addPart(host.id, { x: 16, y: 24 });
    expect(simulationSnapshot(model.doc).parts).toHaveLength(0);
    expect(simulationSnapshot(model.doc).zones[0]).toMatchObject({
      id,
      type: "zone.host",
      w: 320,
      h: 240,
      props: { vcpu: 2, ramGb: 8, priceItem: host.priceItem },
    });
    model.setProperty([id], "ramGb", 16);
    expect(simulationSnapshot(model.doc).zones[0]?.props.ramGb).toBe(16);
    model.undo();
    expect(simulationSnapshot(model.doc).zones[0]?.props.ramGb).toBe(8);
    model.destroy();
  });

  it("names the undo in a note that the next edit clears", () => {
    const model = board();
    const id = model.addPart(api.id, { x: 16, y: 24 });
    model.move([id], 64, 0);
    model.undo();
    expect(model.announcement.peek()).toMatch(/^Undid: /);
    model.move([id], 32, 0);
    expect(model.announcement.peek()).toBe("");
    model.destroy();
  });

  it("commits a drag once, uses grid snapping, and restores it in one undo", () => {
    const model = board();
    const id = model.addPart(api.id, { x: 16, y: 24 });
    let updates = 0;
    model.doc.on("update", () => updates++);
    model.move([id], 23, 12);
    expect(updates).toBe(1);
    expect(model.scene.nodes.get(id)).toMatchObject({ x: 40, y: 40 });
    model.undo();
    expect(model.scene.nodes.get(id)).toMatchObject({ x: 16, y: 24 });
    model.redo();
    expect(model.scene.nodes.get(id)).toMatchObject({ x: 40, y: 40 });
    model.destroy();
  });

  it("inserts a cache into a SQL trace and undoes the whole change", () => {
    const model = board();
    const a = model.addPart(api.id, { x: 0, y: 0 }),
      b = model.addPart(db.id, { x: 400, y: 0 });
    const link = model.connect(a, b);
    expect(model.scene.links.get(link)?.protocol).toBe("sql");
    const c = model.splice(cache.id, link, { x: 200, y: 0 });
    expect(model.scene.links.size).toBe(2);
    expect([...model.scene.links.values()].map((item) => item.protocol).sort()).toEqual([
      "resp",
      "sql",
    ]);
    expect(model.scene.nodes.has(c)).toBe(true);
    model.undo();
    expect(model.scene.nodes.has(c)).toBe(false);
    expect(model.scene.links.has(link)).toBe(true);
    model.redo();
    expect(model.scene.nodes.has(c)).toBe(true);
    expect(model.scene.links.size).toBe(2);
    model.destroy();
  });

  it("duplicates internal links and keeps locked given parts intact", () => {
    const model = board();
    const a = model.addPart(api.id, { x: 0, y: 0 }),
      b = model.addPart(db.id, { x: 400, y: 0 });
    model.connect(a, b);
    const copies = model.duplicate([a, b]);
    expect(copies).toHaveLength(2);
    expect(model.scene.links.size).toBe(2);
    roots(model.doc).nodes.get(a)?.set("locked", true);
    model.delete([a]);
    model.move([a], 40, 40);
    model.rename(a, "Changed");
    expect(model.scene.nodes.get(a)).toMatchObject({ x: 0, y: 0, label: "" });
    model.destroy();
  });

  it("uses map IDs after an imported link is spliced or copied", () => {
    const source = board();
    const a = source.addPart(api.id, { x: 0, y: 0 });
    const b = source.addPart(db.id, { x: 400, y: 0 });
    const link = source.connect(a, b);
    const file = exportDocument(source.doc);
    file.snapshot.links[link] = { ...present(file.snapshot.links[link]), id: link };
    source.destroy();

    const model = new BoardModel(importDocument(file), catalog);
    const cacheId = model.splice(cache.id, link, { x: 200, y: 0 });
    const split = simulationSnapshot(model.doc);
    expect(split.connections).toHaveLength(2);
    expect(new Set(split.connections.map((item) => item.id)).size).toBe(2);
    expect(split.connections.some((item) => item.id === link)).toBe(false);
    expect(split.connections.map((item) => item.id).sort()).toEqual(
      [...model.scene.links.keys()].sort(),
    );
    // Unknown saved fields survive, but cannot replace the entity's map key.
    expect(Object.values(exportDocument(model.doc).snapshot.links).map((item) => item.id)).toEqual([
      link,
      link,
    ]);
    model.duplicate([a, cacheId, b]);
    const copied = simulationSnapshot(model.doc);
    expect(copied.connections).toHaveLength(4);
    expect(new Set(copied.connections.map((item) => item.id)).size).toBe(4);
    model.undo();
    model.undo();
    expect(simulationSnapshot(model.doc).connections.map((item) => item.id)).toEqual([link]);
    model.redo();
    expect(simulationSnapshot(model.doc).connections).toEqual(split.connections);
    model.destroy();
  });

  it("checks typed settings before any part of a transaction changes", () => {
    const model = board();
    const a = model.addPart(api.id, { x: 0, y: 0 });
    expect(() => model.setProperty([a], "replicas", 0)).toThrow();
    expect(() => model.setProperty([a], "replicas", 1.5)).toThrow();
    expect(() => model.setProperty([a], "replicas", Number.NaN)).toThrow();
    model.setProperty([a], "replicas", 3);
    expect(model.scene.nodes.get(a)?.props.replicas).toBe(3);
    model.undo();
    expect(model.scene.nodes.get(a)?.props.replicas).toBe(1);
    model.destroy();
  });

  it("wraps and unwraps without losing the child records", () => {
    const model = board();
    const a = model.addPart(api.id, { x: 16, y: 24 });
    const zone = model.wrap([a]);
    expect(zone).not.toBeNull();
    expect(model.scene.nodes.get(a)?.parent).toBe(zone);
    model.unwrap([zone as string]);
    expect(model.scene.nodes.get(a)?.parent).toBe(null);
    model.undo();
    expect(model.scene.nodes.get(a)?.parent).toBe(zone);
    model.destroy();
  });

  it("uses a spatial index that follows node movement and deletion", () => {
    const model = board();
    const a = model.addPart(api.id, { x: 16, y: 24 });
    expect(model.scene.hit({ x: 30, y: 30 })?.id).toBe(a);
    model.move([a], 512, 0);
    expect(model.scene.hit({ x: 30, y: 30 })).toBeUndefined();
    expect(model.scene.hit({ x: 542, y: 30 })?.id).toBe(a);
    model.delete([a]);
    expect(model.scene.hit({ x: 542, y: 30 })).toBeUndefined();
    model.destroy();
  });
});

describe("document integrity and collaboration", () => {
  it("preserves a remote setting when undoing a local move", () => {
    const a = board(),
      id = a.addPart(api.id, { x: 16, y: 24 });
    const other = new Y.Doc();
    Y.applyUpdate(other, Y.encodeStateAsUpdate(a.doc));
    const b = new BoardModel(other, catalog);
    a.move([id], 80, 0);
    b.setProperty([id], "replicas", 3);
    Y.applyUpdate(a.doc, Y.encodeStateAsUpdate(b.doc));
    a.undo();
    expect(a.scene.nodes.get(id)).toMatchObject({ x: 16, props: { replicas: 3 } });
    Y.applyUpdate(b.doc, Y.encodeStateAsUpdate(a.doc));
    expect(simulationSnapshot(a.doc)).toEqual(simulationSnapshot(b.doc));
    a.destroy();
    b.destroy();
  });

  it("repairs cycles by the smallest id and reports lost references", () => {
    const doc = createDocument(),
      { nodes } = roots(doc);
    doc.transact(() => {
      for (const [id, parent] of [
        ["aaa", "bbb"],
        ["bbb", "aaa"],
        ["ccc", "missing"],
      ] as const)
        nodes.set(
          id,
          nodeRecord({
            kind: "zone",
            type: "zone.host",
            x: 0,
            y: 0,
            w: 100,
            h: 100,
            parent,
            z: "0",
            label: "",
            props: {},
            locked: false,
            v: 1,
          }),
        );
    });
    const result = repairDocument(doc, catalog);
    expect(nodes.get("aaa")?.get("parent")).toBe(null);
    expect(nodes.get("bbb")?.get("parent")).toBe("aaa");
    expect(nodes.get("ccc")?.get("parent")).toBe(null);
    expect(result.issues).toHaveLength(2);
    expect(repairDocument(doc, catalog).issues).toHaveLength(0);
  });

  it("preserves unknown data in files and opens future schemas read-only", () => {
    const model = board();
    const id = model.addPart(api.id, { x: 16, y: 24 });
    roots(model.doc).nodes.get(id)?.set("futureField", { nested: "keep" });
    const file = exportDocument(model.doc);
    file.schema = 2;
    file.snapshot.meta.schema = 2;
    const imported = new BoardModel(importDocument(JSON.parse(JSON.stringify(file))), catalog);
    expect(imported.readOnly.value).toBe(true);
    expect(documentSnapshot(imported.doc).nodes[id]?.futureField).toEqual({ nested: "keep" });
    expect(() => imported.addPart(cache.id, { x: 200, y: 0 })).toThrow("Update available");
    model.destroy();
    imported.destroy();
  });

  it("rejects malformed files before building document state", () => {
    expect(() => importDocument({})).toThrow();
    const model = board(),
      id = model.addPart(api.id, { x: 16, y: 24 });
    const file = exportDocument(model.doc);
    const node = file.snapshot.nodes[id];
    if (node) node.x = Number.POSITIVE_INFINITY;
    expect(() => importDocument(file)).toThrow();
    model.destroy();
  });

  it("sets and clears mutual TLS and a database grant on a link", () => {
    const model = board();
    const first = model.addPart(api.id, { x: 16, y: 24 });
    const second = model.addPart(db.id, { x: 250, y: 24 });
    const link = model.connect(first, second, "sql");
    model.setConnection(link, { mtls: true, grant: "read" });
    expect(simulationSnapshot(model.doc).connections[0]).toMatchObject({
      mtls: true,
      grant: "read",
    });
    model.setConnection(link, { mtls: false, grant: undefined });
    const cleared = present(simulationSnapshot(model.doc).connections[0]);
    expect("mtls" in cleared || "grant" in cleared).toBe(false);
    expect(() => model.setConnection(link, { grant: "owner" as never })).toThrow();
    model.destroy();
  });

  it("rejects invalid imported node IDs and references before building state", () => {
    const model = board();
    const first = model.addPart(api.id, { x: 16, y: 24 });
    const second = model.addPart(db.id, { x: 250, y: 24 });
    model.connect(first, second, "sql");
    const file = exportDocument(model.doc);
    for (const id of ["visit evil.example", "x".repeat(33), "last-line\n", "é"]) {
      const nodeId = structuredClone(file);
      nodeId.snapshot.nodes[id] = present(nodeId.snapshot.nodes[first]);
      delete nodeId.snapshot.nodes[first];
      expect(() => importDocument(nodeId)).toThrow("Board IDs need 1 to 32 ASCII");
      const parent = structuredClone(file);
      present(parent.snapshot.nodes[first]).parent = id;
      expect(() => importDocument(parent)).toThrow("Board IDs need 1 to 32 ASCII");
      const endpoint = structuredClone(file);
      present(Object.values(endpoint.snapshot.links)[0]).to.node = id;
      expect(() => importDocument(endpoint)).toThrow("Board IDs need 1 to 32 ASCII");
      const linkId = structuredClone(file);
      const [key, link] = present(Object.entries(linkId.snapshot.links)[0]);
      linkId.snapshot.links[id] = link;
      delete linkId.snapshot.links[key];
      expect(() => importDocument(linkId)).toThrow("Board IDs need 1 to 32 ASCII");
    }
    const duplicate = structuredClone(file);
    duplicate.snapshot.links[first] = present(Object.values(duplicate.snapshot.links)[0]);
    expect(() => importDocument(duplicate)).toThrow("Duplicate board ID");
    model.destroy();
  });
});
