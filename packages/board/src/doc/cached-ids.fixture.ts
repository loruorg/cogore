// Shared input for unit and browser tests. This file is not part of the board exports.
import * as Y from "yjs";
import { defaultLink } from "../model/board";
import { createDocument, linkRecord, nodeRecord, roots } from "./document";

export type InvalidCachedId = "node" | "link" | "parent" | "endpoint" | "collision";

export function cachedIdDocument(kind?: InvalidCachedId): Y.Doc {
  const doc = createDocument();
  const { nodes, links } = roots(doc);
  for (const id of [kind === "node" ? "bad.node" : "node-a", "node-b"]) {
    nodes.set(
      id,
      nodeRecord({
        kind: "part",
        type: "svc.api.fast",
        x: 0,
        y: 0,
        parent: null,
        props: {},
        label: "",
        z: "0",
        locked: false,
        v: 1,
      }),
    );
  }
  const link = defaultLink("node-a", "node-b", "in", "in", "http2");
  if (kind === "endpoint") link.to.node = "bad.node";
  links.set(
    kind === "link" ? "bad.link" : kind === "collision" ? "node-a" : "link-a",
    linkRecord(link),
  );
  if (kind === "parent") nodes.get("node-a")?.set("parent", "bad.parent");
  return doc;
}

export function cachedIdUpdate(kind: InvalidCachedId): number[] {
  const doc = cachedIdDocument(kind);
  const update = Array.from(Y.encodeStateAsUpdate(doc));
  doc.destroy();
  return update;
}
