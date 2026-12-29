import { readFileSync } from "node:fs";
import type { BoardSnapshot } from "@cogore/schema";
import { describe, expect, it } from "vitest";
import {
  type CatalogDefaults,
  canonicalBoardJson,
  canonicalizeBoard,
  isValidBoardId,
  roundCanonical,
} from "./canonical";

function present<T>(value: T | undefined): T {
  if (value === undefined) throw new Error("Incomplete test fixture.");
  return value;
}

interface CanonicalFixture {
  input: BoardSnapshot;
  defaults: CatalogDefaults;
  expected: string;
}

function fixture(name = "canonical-board"): CanonicalFixture {
  return JSON.parse(
    readFileSync(new URL(`../../schema/generated/${name}.fixture.json`, import.meta.url), "utf8"),
  ) as CanonicalFixture;
}

describe("canonical board contract", () => {
  it("uses the shared ID golden cases and rejects duplicate IDs across entities", () => {
    const data = JSON.parse(
      readFileSync(new URL("../../schema/fixtures/board-ids.json", import.meta.url), "utf8"),
    ) as {
      cases: Array<{ id: string; valid: boolean }>;
      duplicatePairs: Array<Array<"part" | "zone" | "connection">>;
    };
    const base = fixture().input;
    for (const { id, valid } of data.cases) {
      expect(isValidBoardId(id), JSON.stringify(id)).toBe(valid);
      for (const kind of ["part", "zone", "connection"]) {
        const board = structuredClone(base);
        if (kind === "part") present(board.parts[0]).id = id;
        else if (kind === "zone")
          board.zones.push({
            id,
            type: "zone.host",
            x: 0,
            y: 0,
            w: 100,
            h: 100,
            parent: null,
            props: {},
            locked: false,
          });
        else present(board.connections[0]).id = id;
        if (valid) expect(() => canonicalizeBoard(board)).not.toThrow();
        else expect(() => canonicalizeBoard(board)).toThrow("Board IDs need 1 to 32 ASCII");
      }
      if (!valid) {
        for (const field of ["parent", "from", "to"]) {
          const board = structuredClone(base);
          if (field === "parent") present(board.parts[0]).parent = id;
          else if (field === "from") present(board.connections[0]).from.node = id;
          else present(board.connections[0]).to.node = id;
          expect(() => canonicalizeBoard(board)).toThrow("Board IDs need 1 to 32 ASCII");
        }
      }
    }
    for (const pair of data.duplicatePairs) {
      const board = { ...base, parts: [], zones: [], connections: [] } as BoardSnapshot;
      for (const kind of pair) {
        if (kind === "part") board.parts.push({ ...present(base.parts[0]), id: "same" });
        else if (kind === "zone")
          board.zones.push({
            id: "same",
            type: "zone.host",
            x: 0,
            y: 0,
            w: 100,
            h: 100,
            parent: null,
            props: {},
            locked: false,
          });
        else board.connections.push({ ...present(base.connections[0]), id: "same" });
      }
      expect(() => canonicalizeBoard(board)).toThrow("Duplicate board ID");
    }
  });
  it.each(["canonical-board", "canonical-edge"])("matches Rust byte for byte for %s", (name) => {
    const example = fixture(name);
    expect(canonicalBoardJson(example.input, example.defaults)).toBe(example.expected);
    const first = canonicalizeBoard(example.input, example.defaults);
    expect(canonicalizeBoard(first, example.defaults)).toEqual(first);
  });

  it("fills omitted link defaults exactly as Rust does", () => {
    const example = fixture();
    const sparse = {
      ...example.input,
      connections: example.input.connections.map(({ id, from, to, protocol }) => ({
        id,
        from,
        to,
        protocol,
      })),
    } as BoardSnapshot;
    expect(canonicalBoardJson(sparse, example.defaults)).toBe(example.expected);
  });

  it("excludes labels, notes, draw order, and routes from the simulation input", () => {
    const example = fixture();
    const decorated = {
      ...example.input,
      notes: [{ text: "A private board note." }],
      parts: example.input.parts.map((part) => ({
        ...part,
        label: "New label",
        z: "new-order",
        portSides: { out: "top" },
        v: 9,
      })),
      connections: example.input.connections.map((link) => ({
        ...link,
        label: "A route",
        waypoints: [{ x: 20, y: 30 }],
        lane: 4,
      })),
    };
    expect(canonicalBoardJson(decorated, example.defaults)).toBe(example.expected);
  });

  it("keeps the exact cut trace while leaving parallel traces open", () => {
    const example = fixture();
    const first = example.input.connections[0];
    if (!first) throw new Error("Fixture needs a connection.");
    const withCut = {
      ...example.input,
      connections: [
        { ...first, cut: true },
        { ...first, id: "parallel", cut: false },
      ],
    };
    const output = canonicalizeBoard(withCut, example.defaults);
    expect(output.connections.map((link) => [link.id, link.cut])).toEqual([
      [first.id, true],
      ["parallel", false],
    ]);
    expect(canonicalBoardJson(withCut, example.defaults)).not.toBe(example.expected);
  });

  it("keeps mutual TLS and a database grant only when a link sets them", () => {
    const example = fixture();
    const first = present(example.input.connections[0]);
    const off = { ...example.input, connections: [{ ...first, mtls: false }] };
    expect(canonicalBoardJson(off, example.defaults)).toBe(example.expected);
    const on = {
      ...example.input,
      connections: [{ ...first, mtls: true, grant: "read" as const }],
    };
    const link = present(canonicalizeBoard(on, example.defaults).connections[0]);
    expect([link.mtls, link.grant]).toEqual([true, "read"]);
  });

  it("uses the same rule at negative half values and removes negative zero", () => {
    expect(roundCanonical(-0.0000005)).toBe(0);
    expect(roundCanonical(-0.0000015)).toBe(-0.000001);
    expect(roundCanonical(0.0000015)).toBe(0.000002);
    expect(Object.is(roundCanonical(-0), -0)).toBe(false);
  });

  it("rejects values that cannot enter an authoritative run", () => {
    for (const value of [Number.NaN, Number.POSITIVE_INFINITY, Number.NEGATIVE_INFINITY, 1e13]) {
      expect(() => roundCanonical(value)).toThrow();
    }
  });
});
