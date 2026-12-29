import type { BoardSnapshot, LevelSpec, PartSpec } from "@cogore/schema";
import { LAB_ONLY_PARTS } from "@cogore/schema";
import { describe, expect, it } from "vitest";
import * as Y from "yjs";
import fixed from "../../../../crates/cli/src/path_pack/fixtures/frame/level.json";
import extension from "../../../content/catalog/path/extension.json";
import { createDocument } from "../doc/document";
import { BoardModel } from "./board";
import { queueBoardViolations, queueScope, scopedPartAllowed } from "./queue-policy";

const level = () => structuredClone(fixed.spec) as unknown as LevelSpec;
const parts = () =>
  new Map(
    Object.values(extension.parts).map((part) => [part.id, structuredClone(part) as PartSpec]),
  );
const ids = Object.keys(extension.parts).sort();

describe("fixed Path part scope", () => {
  it("uses the exact separate catalog and never permits a Path part addition", () => {
    expect(
      LAB_ONLY_PARTS.filter(([, scope]) => scope === "path")
        .map(([id]) => id)
        .sort(),
    ).toEqual(ids);
    expect(ids).toHaveLength(20);
    const path = level();
    expect(queueScope(path)).toBe("path");
    path.limits.allowedParts = ids;
    path.limits.bannedParts = [];
    for (const id of ids) {
      expect(scopedPartAllowed(id, path)).toBe(false);
      expect(scopedPartAllowed(id, undefined)).toBe(false);
      const fluid = level();
      fluid.lab = null;
      expect(scopedPartAllowed(id, fluid)).toBe(false);
    }
  });

  it("rejects direct additions without changing the board document", () => {
    const path = level();
    path.limits.allowedParts = ids;
    path.limits.bannedParts = [];
    const board = new BoardModel(createDocument(), parts(), path);
    try {
      const before = Y.encodeStateAsUpdate(board.doc);
      for (const id of ids) {
        expect(board.canAddPart(id)).toBe(false);
        expect(() => board.addPart(id, { x: 0, y: 0 })).toThrow();
        expect(Y.encodeStateAsUpdate(board.doc)).toEqual(before);
      }
    } finally {
      board.destroy();
      board.doc.destroy();
    }
  });

  it("requires trusted Path scope for existing reserved IDs", () => {
    const path = level();
    const fluid = level();
    fluid.lab = null;
    const board = {
      parts: ids.map((type, index) => ({ id: `p${index}`, type })),
      connections: [],
      zones: [],
    } as unknown as BoardSnapshot;
    expect(queueBoardViolations(path, board, parts())).toEqual([]);
    expect(queueBoardViolations(fluid, board, parts())).toEqual(board.parts.map((part) => part.id));
  });
});
