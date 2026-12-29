import type { BoardSnapshot, LevelSpec, PartSpec, WorkQueueSpecV2 } from "@cogore/schema";
import { LAB_ONLY_PARTS, WORK_QUEUE_ROUTES_V2 } from "@cogore/schema";
import { describe, expect, it } from "vitest";
import * as Y from "yjs";
import { createDocument, exportDocument, roots, simulationSnapshot } from "../doc/document";
import { BoardModel } from "./board";
import { queueBoardViolations } from "./queue-policy";
import fixture from "./queue-v2.fixture.json";

const catalog = () =>
  new Map(
    Object.values(fixture.catalog.parts).map((part) => [
      part.id,
      structuredClone(part) as PartSpec,
    ]),
  );
const level = () => structuredClone(fixture.challenge.stages[0]!.level) as unknown as LevelSpec;
const snapshot = () => structuredClone(fixture.reference) as unknown as BoardSnapshot;
const model = (source = level(), parts = catalog(), board = snapshot()) =>
  new BoardModel(createDocument(board), parts, source);
function dispose(board: BoardModel) {
  board.destroy();
  board.doc.destroy();
}
function source(level: LevelSpec) {
  if (level.lab?.kind !== "workQueue") throw new Error("Missing source");
  return level.lab.source as WorkQueueSpecV2;
}

describe("queue V2 board commands", () => {
  it("shows only scoped design roles and rejects direct protected or foreign additions", () => {
    const board = model();
    try {
      for (const [type, scope] of LAB_ONLY_PARTS) {
        if (scope !== "workQueueV2") {
          expect(board.canAddPart(type)).toBe(false);
          continue;
        }
        const anchor = ["queue.producer", "queue.worker", "queue.inbox"].includes(type);
        expect(board.canAddPart(type)).toBe(!anchor);
        if (anchor) expect(() => board.addPart(type, { x: 0, y: 0 })).toThrow();
      }
      const free = new BoardModel(createDocument(), catalog());
      try {
        for (const [type] of LAB_ONLY_PARTS) expect(free.canAddPart(type)).toBe(false);
      } finally {
        dispose(free);
      }
    } finally {
      dispose(board);
    }
  });
  it("allows the four integer controls, preserves anchor geometry and supports undo and redo", () => {
    const board = model();
    try {
      const inbox = source(level()).bindings.queueId;
      const dispatcher = snapshot().parts.find((part) => part.type === "queue.dispatcher")!.id;
      const timer = snapshot().parts.find((part) => part.type === "queue.timer")!.id;
      const before = simulationSnapshot(board.doc).parts.find((part) => part.id === inbox)!;
      board.setProperty([inbox], "capacityJobs", 7);
      expect(board.scene.nodes.get(inbox)?.props.capacityJobs).toBe(7);
      board.undo();
      expect(board.scene.nodes.get(inbox)?.props.capacityJobs).toBe(before.props.capacityJobs);
      board.redo();
      expect(board.scene.nodes.get(inbox)?.props.capacityJobs).toBe(7);
      board.setProperty([inbox], "maxAttempts", 2);
      board.setProperty([dispatcher], "visibilityTimeoutMs", 61);
      board.setProperty([timer], "retryDelayMs", 9);
      board.move([inbox], 16, 16);
      board.setParent(inbox, null);
      board.rename(inbox, "Changed");
      expect(board.duplicate([inbox])).toEqual([]);
      board.delete([inbox]);
      const after = simulationSnapshot(board.doc).parts.find((part) => part.id === inbox)!;
      expect({ ...after, props: before.props }).toEqual(before);
      expect(board.tuneErrors.peek()).toEqual([]);
    } finally {
      dispose(board);
    }
  });
  it("applies source and catalog bounds and rejects fractional, negative-zero and mixed writes atomically", () => {
    const input = level();
    source(input).policy.capacityJobs = { min: 4, max: 12 };
    const board = model(input);
    try {
      const inbox = source(input).bindings.queueId,
        worker = source(input).bindings.workerIds[0]!;
      expect(board.propertySpec(inbox, "capacityJobs")).toMatchObject({ min: 4, max: 12 });
      for (const value of [0, 3, 13, 1.5, NaN, Infinity, -0])
        expect(() => board.setProperty([inbox], "capacityJobs", value)).toThrow();
      const before = Y.encodeStateAsUpdate(board.doc);
      expect(() => board.setProperty([inbox, worker], "capacityJobs", 10)).toThrow();
      expect(Y.encodeStateAsUpdate(board.doc)).toEqual(before);
      for (const key of [
        "lat",
        "lon",
        "reservationMode",
        "completionMode",
        "deadLetters",
        "activeWorkers",
      ])
        expect(() => board.setProperty([inbox], key, 1)).toThrow();
    } finally {
      dispose(board);
    }
  });
  it("requires an editable numeric catalog rule for the Inbox exception", () => {
    const parts = catalog();
    parts.get("queue.inbox")!.props.capacityJobs!.editable = false;
    const board = model(level(), parts);
    try {
      const inbox = source(level()).bindings.queueId;
      expect(board.canSetProperty(inbox, "capacityJobs")).toBe(false);
      expect(() => board.setProperty([inbox], "capacityJobs", 12)).toThrow();
      expect(board.tuneErrors.peek()).toEqual([]);
    } finally {
      dispose(board);
    }
  });
  it("rejects imported anchor changes without modifying the current document", () => {
    const board = model();
    try {
      const inbox = source(level()).bindings.queueId;
      for (const change of [
        (value: BoardSnapshot) => {
          value.parts = value.parts.filter((part) => part.id !== inbox);
        },
        (value: BoardSnapshot) => {
          value.parts.find((part) => part.id === inbox)!.locked = false;
        },
        (value: BoardSnapshot) => {
          value.parts.find((part) => part.id === inbox)!.x += 8;
        },
        (value: BoardSnapshot) => {
          value.parts.find((part) => part.id === inbox)!.type = "queue.records";
        },
        (value: BoardSnapshot) => {
          value.parts.find((part) => part.id === inbox)!.props.maxAttempts = 1.5;
        },
      ]) {
        const invalid = snapshot();
        change(invalid);
        const doc = createDocument(invalid);
        const before = Y.encodeStateAsUpdate(board.doc);
        expect(() => board.importFile(exportDocument(doc))).toThrow();
        expect(Y.encodeStateAsUpdate(board.doc)).toEqual(before);
        doc.destroy();
      }
      const valid = snapshot();
      valid.parts.find((part) => part.id === inbox)!.props.capacityJobs = 7;
      const doc = createDocument(valid);
      board.importFile(exportDocument(doc));
      doc.destroy();
      expect(board.scene.nodes.get(inbox)?.props.capacityJobs).toBe(7);
      board.undo();
      expect(board.tuneErrors.peek()).toEqual([]);
      board.redo();
      expect(board.scene.nodes.get(inbox)?.props.capacityJobs).toBe(7);
    } finally {
      dispose(board);
    }
  });
  it("keeps trusted anchors protected after a cached document clears its lock flag", () => {
    const board = model();
    try {
      const worker = source(level()).bindings.workerIds[0]!;
      roots(board.doc).nodes.get(worker)!.set("locked", false);
      expect(board.isLocked(worker)).toBe(true);
      const point = { x: board.scene.nodes.get(worker)!.x, y: board.scene.nodes.get(worker)!.y };
      board.move([worker], 32, 32);
      board.delete([worker]);
      expect(board.scene.nodes.get(worker)).toMatchObject(point);
      expect(board.tuneErrors.peek()).toContain(worker);
    } finally {
      dispose(board);
    }
  });
  it("connects only an explicit native port pair and prevents a second active destination", () => {
    const input = level(),
      initial = snapshot();
    initial.connections = [];
    const board = model(input, catalog(), initial);
    try {
      const worker = source(input).bindings.workerIds[0]!;
      const dispatcher = initial.parts.find((part) => part.type === "queue.dispatcher")!.id;
      const choices = board.connectionChoices(worker, dispatcher);
      expect(choices.map((choice) => [choice.from, choice.to])).toEqual([
        ["reserve", "reserve"],
        ["complete", "complete"],
        ["fail", "fail"],
      ]);
      expect(() => board.connect(worker, dispatcher)).toThrow("Select the source");
      expect(() =>
        board.connect(worker, dispatcher, "http2", { from: "fail", to: "reserve" }),
      ).toThrow();
      const pair = choices.find((choice) => choice.from === "reserve")!;
      const link = board.connect(worker, dispatcher, pair.protocol, pair);
      expect(() => board.connect(worker, dispatcher, pair.protocol, pair)).toThrow();
      board.cut([link]);
      const second = board.connect(worker, dispatcher, pair.protocol, pair);
      expect(() => board.cut([link], false)).toThrow("active route");
      expect(() => board.setConnection(link, { cut: false })).toThrow("active route");
      board.delete([second]);
      board.cut([link], false);
      board.undo();
      expect(board.scene.links.get(link)?.cut).toBe(true);
      board.redo();
      expect(board.scene.links.get(link)?.cut).toBe(false);
      expect(() => board.setConnection(link, { timeoutMs: 5 })).toThrow();
    } finally {
      dispose(board);
    }
  });
  it("uses every generated port pair and excludes direction-only false pairs", () => {
    const input = level(),
      initial = snapshot();
    initial.connections = [];
    const board = model(input, catalog(), initial);
    try {
      for (const [fromType, from, toType, to] of WORK_QUEUE_ROUTES_V2) {
        const a = initial.parts.find((part) => part.type === fromType)!,
          b = initial.parts.find((part) => part.type === toType)!;
        expect(board.connectionChoices(a.id, b.id)).toContainEqual({ from, to, protocol: "http2" });
      }
      const worker = initial.parts.find((part) => part.type === "queue.worker")!,
        store = initial.parts.find((part) => part.type === "queue.records")!;
      expect(board.connectionChoices(worker.id, store.id)).toEqual([
        { from: "complete", to: "write", protocol: "http2" },
      ]);
    } finally {
      dispose(board);
    }
  });
  it("checks source part/link limits and carries both complete designs across all six stages", () => {
    for (const candidate of [fixture.reference, fixture.alternative]) {
      for (const stage of fixture.challenge.stages) {
        const input = stage.level as unknown as LevelSpec,
          board = candidate as unknown as BoardSnapshot;
        expect(queueBoardViolations(input, board, catalog())).toEqual([]);
      }
    }
    const input = level();
    source(input).policy.maxParts = snapshot().parts.length;
    source(input).policy.maxLinks = snapshot().connections.length;
    const board = model(input);
    try {
      expect(() => board.addPart("queue.records", { x: 0, y: 0 })).toThrow("size");
    } finally {
      dispose(board);
    }
  });
});
