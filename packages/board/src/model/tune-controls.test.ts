import type { BoardSnapshot, LevelSpec, PartSpec, TuneControls } from "@cogore/schema";
import { describe, expect, it } from "vitest";
import * as Y from "yjs";
import client from "../../../content/catalog/parts/client.web.json";
import db from "../../../content/catalog/parts/db.kv.json";
import host from "../../../content/catalog/parts/host.vps.2-8.json";
import api from "../../../content/catalog/parts/svc.api.fast.json";
import fixture from "../../../schema/fixtures/tune-controls.json";
import { canonicalizeBoard } from "../canonical";
import { createDocument, exportDocument, roots, simulationSnapshot } from "../doc/document";
import { BoardModel } from "./board";
import { catalogDefaults, type TuneLevel, tuneControlViolations } from "./tune-controls";

const catalog = new Map([client, api, db, host].map((part) => [part.id, part as PartSpec]));
const given = canonicalizeBoard(fixture.given as unknown as BoardSnapshot);
const policy = fixture.policy as TuneControls;
function model(controls: TuneControls | null = policy) {
  return new BoardModel(createDocument(given), catalog, {
    type: "tune",
    given,
    tuneControls: controls,
  });
}
describe("authored Tune controls", () => {
  it("matches the native golden on canonical settings and defaults", () => {
    for (const example of fixture.cases) {
      expect(
        tuneControlViolations(
          policy,
          given,
          example.board as unknown as BoardSnapshot,
          catalogDefaults(catalog),
        ),
        example.name,
      ).toEqual(example.expected);
    }
  });
  it("permits listed controls on locked Tune parts and rejects other direct writes", () => {
    const board = model();
    expect(board.scene.nodes.get("db")?.locked).toBe(true);
    board.setProperty(["db"], "readQuorum", 2);
    expect(board.scene.nodes.get("db")?.props.readQuorum).toBe(2);
    for (const [key, value] of [
      ["replicas", 1],
      ["readYourWrites", true],
      ["bootS", 0],
    ] as const) {
      expect(() => board.setProperty(["db"], key, value)).toThrow("fixed for this level");
    }
    expect(board.tuneErrors.peek()).toEqual([]);
    board.destroy();
  });
  it("checks every nested leaf before a connection patch commits", () => {
    const board = model(),
      id = "users-api";
    const link = board.scene.links.get(id)!;
    board.setConnection(id, { backoff: { ...link.backoff, baseMs: 250 } });
    expect(() =>
      board.setConnection(id, { pool: { ...link.pool, maxConnections: 12, keepAlive: false } }),
    ).toThrow("fixed for this level");
    expect(board.scene.links.get(id)?.pool.maxConnections).toBe(6);
    expect(() => board.setConnection(id, { protocol: "http1" })).toThrow("fixed for this level");
    board.setConnection(id, { pool: { ...link.pool, maxConnections: 12 } });
    expect(() => board.cut([id])).toThrow("fixed for this level");
    board.destroy();
  });
  it("rejects a forbidden import without changing the saved document", () => {
    const board = model(),
      before = Y.encodeStateAsUpdate(board.doc);
    const invalid = createDocument(
      fixture.cases.find((example) => example.name === "replica-count-bypass")!
        .board as unknown as BoardSnapshot,
    );
    expect(() => board.importFile(exportDocument(invalid))).toThrow("fixed for this level");
    expect(Y.encodeStateAsUpdate(board.doc)).toEqual(before);
    invalid.destroy();
    board.destroy();
  });
  it("shows forbidden remote changes and does not let document metadata replace the policy", () => {
    const board = model();
    const peer = new Y.Doc();
    Y.applyUpdate(peer, Y.encodeStateAsUpdate(board.doc));
    peer.transact(() => {
      roots(peer).meta.set("tuneControls", { parts: { db: ["replicas"] }, connections: {} });
      (roots(peer).nodes.get("db")!.get("props") as Y.Map<unknown>).set("replicas", 1);
    });
    Y.applyUpdate(board.doc, Y.encodeStateAsUpdate(peer));
    expect(board.tuneErrors.peek()).toContain("db");
    expect(board.canSetProperty("db", "replicas")).toBe(false);
    peer.destroy();
    board.destroy();
  });
  it("keeps old Tune behavior when the policy is absent or null", () => {
    for (const level of [
      { type: "tune", given },
      { type: "tune", given, tuneControls: null },
    ] satisfies TuneLevel[]) {
      const board = new BoardModel(createDocument(given), catalog, level);
      board.setProperty(["db"], "replicas", 2);
      expect(
        simulationSnapshot(board.doc).parts.find((part) => part.id === "db")?.props.replicas,
      ).toBe(2);
      board.destroy();
    }
  });
  it("fixes replica population from authored timing even without a control policy", () => {
    for (const type of ["build", "fix", "tune"] as const) {
      const fixed = structuredClone(given);
      fixed.parts.find((part) => part.id === "db")!.locked = false;
      fixed.parts.find((part) => part.id === "api")!.locked = false;
      const level: TuneLevel = {
        type,
        given: fixed,
        replicationTiming: { db: { applyDelaySeconds: [0, 0.05, 0.15] } },
      };
      const board = new BoardModel(createDocument(fixed), catalog, level);
      expect(board.canSetProperty("db", "replicas")).toBe(false);
      expect(() => board.setProperty(["db"], "replicas", 1)).toThrow("fixed for this level");
      expect(board.canSetProperty("db", "replicaLagS")).toBe(false);
      expect(() => board.setProperty(["db"], "replicaLagS", 0)).toThrow("fixed for this level");
      expect(board.replicaDelays("db")).toEqual([0, 0.05, 0.15]);
      const delays = board.replicaDelays("db")! as number[];
      delays[1] = 0;
      expect(board.replicaDelays("db")).toEqual([0, 0.05, 0.15]);
      board.setProperty(["api"], "replicas", 2);
      expect(["api", "db"].some((id) => !board.canSetProperty(id, "replicas"))).toBe(true);
      expect(() => board.setProperty(["api", "db"], "replicas", 1)).toThrow("fixed for this level");
      expect(board.scene.nodes.get("api")!.props.replicas).toBe(2);
      expect(board.scene.nodes.get("db")!.props.replicas).toBe(3);
      board.setProperty(["db"], "readQuorum", 2);
      const bad = structuredClone(fixed);
      bad.parts.find((part) => part.id === "db")!.props.replicas = 1;
      const invalid = createDocument(bad),
        before = Y.encodeStateAsUpdate(board.doc);
      expect(() => board.importFile(exportDocument(invalid))).toThrow("fixed for this level");
      expect(Y.encodeStateAsUpdate(board.doc)).toEqual(before);
      invalid.destroy();
      (roots(board.doc).nodes.get("db")!.get("props") as Y.Map<unknown>).set("replicas", 1);
      expect(board.tuneErrors.peek()).toContain("db");
      board.destroy();
    }
  });
  it("treats prototype-shaped board IDs as data", () => {
    const renamed = structuredClone(given);
    const db = renamed.parts.find((part) => part.id === "db")!;
    db.id = "constructor";
    for (const link of renamed.connections) if (link.to.node === "db") link.to.node = "constructor";
    const board = new BoardModel(createDocument(renamed), catalog, {
      type: "tune",
      given: renamed,
      tuneControls: { parts: {}, connections: {} },
    });
    expect(board.canSetProperty("constructor", "readQuorum")).toBe(false);
    expect(board.tuneErrors.peek()).toEqual([]);
    expect(() => board.setProperty(["constructor"], "readQuorum", 2)).toThrow(
      "fixed for this level",
    );
    board.destroy();
  });
  it("copies the authored policy before caller data can change", () => {
    const level = { type: "tune", given, tuneControls: structuredClone(policy) } as LevelSpec;
    const board = new BoardModel(createDocument(given), catalog, level);
    level.tuneControls!.parts.db!.push("replicas");
    expect(board.canSetProperty("db", "replicas")).toBe(false);
    board.destroy();
  });
});
