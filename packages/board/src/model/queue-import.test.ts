import type { BoardSnapshot, LevelSpec, PartSpec } from "@cogore/schema";
import { describe, expect, it } from "vitest";
import * as Y from "yjs";
import db from "../../../content/catalog/parts/db.postgres.json";
import api from "../../../content/catalog/parts/svc.api.fast.json";
import { createDocument, exportDocument, simulationSnapshot } from "../doc/document";
import type { BoardFile } from "../doc/schema";
import { BoardModel } from "./board";
import fixture from "./queue-v2.fixture.json";

const snapshot = () => structuredClone(fixture.reference) as unknown as BoardSnapshot;
const catalog = () =>
  new Map(
    Object.values(fixture.catalog.parts).map((part) => [
      part.id,
      structuredClone(part) as PartSpec,
    ]),
  );
function file() {
  const doc = createDocument(snapshot());
  try {
    return exportDocument(doc);
  } finally {
    doc.destroy();
  }
}
function dispose(board: BoardModel) {
  board.destroy();
  board.doc.destroy();
}
const cases: [string, (file: BoardFile) => void][] = [
  [
    "unknown source port",
    (file) => {
      Object.values(file.snapshot.links)[0]!.from.port = "caller-port";
    },
  ],
  [
    "unknown destination port",
    (file) => {
      Object.values(file.snapshot.links)[0]!.to.port = "caller-port";
    },
  ],
  [
    "missing source actor",
    (file) => {
      Object.values(file.snapshot.links)[0]!.from.node = "missingNode1";
    },
  ],
  [
    "missing destination actor",
    (file) => {
      Object.values(file.snapshot.links)[0]!.to.node = "missingNode1";
    },
  ],
  [
    "known port with wrong direction",
    (file) => {
      Object.values(file.snapshot.links)[0]!.to.port = "ready";
    },
  ],
  [
    "unsupported role pair",
    (file) => {
      Object.values(file.snapshot.links)[0]!.to = { node: "wqDispatch00", port: "records" };
    },
  ],
  [
    "wrong protocol",
    (file) => {
      Object.values(file.snapshot.links)[0]!.protocol = "http1";
    },
  ],
  [
    "invalid cut route",
    (file) => {
      const link = Object.values(file.snapshot.links)[0]!;
      link.cut = true;
      link.from.port = "caller-port";
    },
  ],
  [
    "second active destination",
    (file) => {
      file.snapshot.links.callerRoute1 = structuredClone(Object.values(file.snapshot.links)[0]!);
    },
  ],
];

describe("V2 import route boundary", () => {
  it.each(cases)("rejects %s before repair and keeps the accepted document", (_name, change) => {
    const level = structuredClone(fixture.challenge.stages[0]!.level) as unknown as LevelSpec;
    const board = new BoardModel(createDocument(snapshot()), catalog(), level);
    try {
      const input = file();
      change(input);
      const before = Y.encodeStateAsUpdate(board.doc);
      const prior = simulationSnapshot(board.doc);
      expect(() => board.importFile(input)).toThrow();
      expect(Y.encodeStateAsUpdate(board.doc)).toEqual(before);
      expect(simulationSnapshot(board.doc)).toEqual(prior);
      expect(board.tuneErrors.peek()).toEqual([]);
      expect(board.undoManager.undoStack).toHaveLength(0);
      const valid = file();
      valid.snapshot.nodes.wqQueue00001!.props.capacityJobs = 7;
      board.importFile(valid);
      expect(board.scene.nodes.get("wqQueue00001")!.props.capacityJobs).toBe(7);
      expect(board.tuneErrors.peek()).toEqual([]);
      board.undo();
      expect(simulationSnapshot(board.doc)).toEqual(prior);
    } finally {
      dispose(board);
    }
  });
  it("keeps missing and cut routes available as editable designs", () => {
    const level = structuredClone(fixture.challenge.stages[0]!.level) as unknown as LevelSpec;
    const board = new BoardModel(createDocument(snapshot()), catalog(), level);
    try {
      const cut = file();
      cut.snapshot.links.callerRoute1 = {
        ...structuredClone(Object.values(cut.snapshot.links)[0]!),
        cut: true,
      };
      board.importFile(cut);
      expect(board.scene.links.get("callerRoute1")!.cut).toBe(true);
      expect(board.tuneErrors.peek()).toEqual([]);
      const empty = file();
      empty.snapshot.links = {};
      board.importFile(empty);
      expect(board.scene.links.size).toBe(0);
      expect(board.tuneErrors.peek()).toEqual([]);
    } finally {
      dispose(board);
    }
  });
  it("keeps ordinary-board repair for a removed output port", () => {
    const parts = new Map([api, db].map((part) => [part.id, part as unknown as PartSpec]));
    const board = new BoardModel(createDocument(), parts);
    try {
      const from = board.addPart(api.id, { x: 0, y: 0 });
      const to = board.addPart(db.id, { x: 240, y: 0 });
      const choice = board.connectionChoices(from, to)[0]!;
      const id = board.connect(from, to, choice.protocol, choice);
      const input = exportDocument(board.doc);
      input.snapshot.links[id]!.from.port = "removed-port";
      board.importFile(input);
      expect(board.scene.links.get(id)!.from.port).toBe(choice.from);
      expect(board.issues.peek()).toContainEqual(
        expect.objectContaining({ kind: "missingPort", repaired: true, linkId: id }),
      );
      expect(board.tuneErrors.peek()).toEqual([]);
    } finally {
      dispose(board);
    }
  });
});
