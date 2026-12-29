import type * as Y from "yjs";
import { assertBoardId } from "../canonical";
import type { Catalog } from "../model/catalog";
import { assertBoardMap } from "../placement";
import { REPAIR, roots } from "./document";
import { BOARD_SCHEMA_VERSION, type IntegrityIssue, type MigrationResult } from "./schema";

/** Reject invalid identities before a repair can change the document. */
export function assertDocumentIds(doc: Y.Doc): void {
  const { nodes, links } = roots(doc);
  for (const [id, node] of nodes) {
    assertBoardId(id);
    const parent = node.get("parent");
    if (parent !== undefined && parent !== null) assertBoardId(parent);
  }
  for (const [id, link] of links) {
    assertBoardId(id);
    if (nodes.has(id)) throw new TypeError("Duplicate board ID.");
    for (const side of ["from", "to"]) {
      const endpoint = link.get(side) as { node?: unknown } | undefined;
      if (endpoint !== undefined && endpoint !== null) assertBoardId(endpoint.node);
    }
  }
}

export function repairDocument(doc: Y.Doc, catalog: Catalog): MigrationResult {
  assertDocumentIds(doc);
  const { meta, nodes, links } = roots(doc);
  assertBoardMap(meta.get("map"));
  const version = Number(meta.get("schema") ?? 1);
  if (version > BOARD_SCHEMA_VERSION)
    return {
      fromVersion: version,
      toVersion: version,
      readOnly: true,
      issues: [{ kind: "newerSchema", repaired: false, textKey: "board.updateAvailable" }],
    };
  const issues: IntegrityIssue[] = [];
  doc.transact(() => {
    for (const [id, node] of [...nodes.entries()].sort(([a], [b]) =>
      a < b ? -1 : a > b ? 1 : 0,
    )) {
      const parent = node.get("parent");
      if (typeof parent === "string" && !nodes.has(parent)) {
        node.set("parent", null);
        issues.push({
          kind: "missingParent",
          nodeId: id,
          repaired: true,
          textKey: "board.parentMissing",
        });
      }
      const chain: string[] = [];
      let current: string | null = id;
      while (current !== null && nodes.has(current)) {
        const index = chain.indexOf(current);
        if (index !== -1) {
          const detach = chain.slice(index).sort()[0];
          if (detach) {
            nodes.get(detach)?.set("parent", null);
            issues.push({
              kind: "containmentCycle",
              nodeId: detach,
              repaired: true,
              textKey: "board.cycleRepaired",
            });
          }
          break;
        }
        chain.push(current);
        const next: unknown = nodes.get(current)?.get("parent");
        current = typeof next === "string" ? next : null;
      }
      if (node.get("kind") === "part" && !catalog.has(String(node.get("type")))) {
        issues.push({
          kind: "unknownType",
          nodeId: id,
          repaired: false,
          textKey: "board.unknownPart",
        });
      }
    }
    for (const [id, link] of links) {
      const from = link.get("from") as { node: string; port: string } | undefined;
      const to = link.get("to") as { node: string; port: string } | undefined;
      if (!from || !to || !nodes.has(from.node) || !nodes.has(to.node)) {
        links.delete(id);
        issues.push({
          kind: "missingNode",
          linkId: id,
          repaired: true,
          textKey: "board.linkRemoved",
        });
        continue;
      }
      for (const [side, endpoint] of [
        ["from", from],
        ["to", to],
      ] as const) {
        const spec = catalog.get(String(nodes.get(endpoint.node)?.get("type")));
        if (!spec || spec.ports.some((port) => port.id === endpoint.port)) continue;
        const port = spec.ports.find(
          (port) =>
            port.dir !== (side === "from" ? "in" : "out") &&
            port.protocols.includes(link.get("protocol") as never),
        );
        if (port) link.set(side, { ...endpoint, port: port.id });
        issues.push({
          kind: "missingPort",
          linkId: id,
          repaired: Boolean(port),
          textKey: port ? "board.portRepaired" : "board.portMissing",
        });
      }
    }
    if (version < BOARD_SCHEMA_VERSION) meta.set("schema", BOARD_SCHEMA_VERSION);
  }, REPAIR);
  return { fromVersion: version, toVersion: BOARD_SCHEMA_VERSION, readOnly: false, issues };
}
