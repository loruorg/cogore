import { describe, expect, it } from "vitest";
import * as Y from "yjs";
import { cachedIdDocument, type InvalidCachedId } from "./cached-ids.fixture";
import { documentSnapshot, nodeRecord, roots } from "./document";
import { assertDocumentIds, repairDocument } from "./integrity";

describe("cached board identities", () => {
  for (const kind of [
    "node",
    "link",
    "parent",
    "endpoint",
    "collision",
  ] as const satisfies InvalidCachedId[]) {
    it(`rejects an invalid ${kind} before repair without changing CRDT bytes`, () => {
      const doc = cachedIdDocument(kind);
      const bytes = Y.encodeStateAsUpdate(doc);
      const snapshot = documentSnapshot(doc);
      expect(() => repairDocument(doc, new Map())).toThrow(/board ID/i);
      expect(documentSnapshot(doc)).toEqual(snapshot);
      expect(Y.encodeStateAsUpdate(doc)).toEqual(bytes);
      doc.destroy();
    });
  }

  it("accepts 32-character IDs and keeps catalog and port IDs unchanged", () => {
    const doc = cachedIdDocument();
    const { nodes, links } = roots(doc);
    const id = `${"A".repeat(30)}_-`;
    nodes.set(
      id,
      nodeRecord({
        kind: "note",
        type: "note.text",
        x: 0,
        y: 0,
        parent: null,
        props: {},
        label: "Kept note",
        z: "1",
        locked: false,
        v: 1,
      }),
    );
    nodes.get("node-a")?.set("parent", id);
    links.get("link-a")?.set("from", { node: "node-a", port: "input.v2" });
    expect(() => assertDocumentIds(doc)).not.toThrow();
    expect(nodes.get("node-a")?.get("type")).toBe("svc.api.fast");
    expect(links.get("link-a")?.get("from")).toEqual({ node: "node-a", port: "input.v2" });
    doc.destroy();
  });
});
