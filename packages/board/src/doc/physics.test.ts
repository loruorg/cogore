import { readFileSync } from "node:fs";
import type { PropertyValue } from "@cogore/schema";
import { describe, expect, it } from "vitest";
import * as Y from "yjs";
import { canonicalBoardJson, canonicalizeBoard } from "../canonical";
import { assertRegion, connectionPhysics, LINK_MEDIA, REGION_IDS } from "../physics";
import {
  createDocument,
  documentSnapshot,
  exportDocument,
  importDocument,
  roots,
  simulationSnapshot,
} from "./document";
import { physicsBoard } from "./physics.fixture";

function first<T>(array: T[]): T {
  if (array[0] === undefined) throw Error("The fixture has no first record.");
  return array[0];
}
const badRegions = [
  undefined,
  null,
  "",
  "eu",
  "EU-WEST",
  " eu-west",
  "eu-west ",
  "__proto__",
  1,
  false,
  [],
  ["eu-west"],
  {},
];
const badLengths = [
  undefined,
  null,
  -1,
  -0.000001,
  1_000_000_000.0001,
  NaN,
  Infinity,
  -Infinity,
  0.0000001,
  0.0000005,
  1.2345678,
  "1",
  false,
  [],
  {},
];
const badMedia = [undefined, null, "", "glass", "SMF", " smf", "smf ", 0, false, [], {}];

describe("physical board document fields", () => {
  it("matches the exact generated medium and region enums and the network catalog", () => {
    const schema = JSON.parse(
      readFileSync(new URL("../../../schema/generated/board.schema.json", import.meta.url), "utf8"),
    );
    const catalog = JSON.parse(
      readFileSync(new URL("../../../content/catalog/network.json", import.meta.url), "utf8"),
    );
    expect(LINK_MEDIA).toEqual(schema.$defs.Medium.enum);
    expect(REGION_IDS).toEqual(schema.$defs.RegionId.enum);
    expect(REGION_IDS).toEqual(catalog.regions.map((region: { id: string }) => region.id));
  });

  it("keeps omitted fields absent and independent, with no new link defaults", () => {
    const board = physicsBoard();
    for (const physical of [{}, { medium: "smf" }, { lengthM: 0 }]) {
      Object.assign(first(board.connections), physical);
      const output = first(canonicalizeBoard(board).connections);
      expect(Object.hasOwn(output, "medium")).toBe(
        Object.hasOwn(first(board.connections), "medium"),
      );
      expect(Object.hasOwn(output, "lengthM")).toBe(
        Object.hasOwn(first(board.connections), "lengthM"),
      );
      const source = createDocument(board);
      const imported = importDocument(exportDocument(source));
      try {
        expect(simulationSnapshot(imported)).toEqual(canonicalizeBoard(board));
      } finally {
        source.destroy();
        imported.destroy();
      }
      delete first(board.connections).medium;
      delete first(board.connections).lengthM;
    }
    expect(connectionPhysics({})).toEqual({});
  });

  it("keeps each medium and accepted length in canonical bytes and CRDT copies", () => {
    for (const medium of LINK_MEDIA) {
      for (const lengthM of [0, -0, 0.000001, 1.234567, 20, 999999999.999999, 1_000_000_000]) {
        const board = physicsBoard();
        Object.assign(first(board.connections), { medium, lengthM });
        const source = createDocument(board);
        const imported = importDocument(exportDocument(source));
        const copy = new Y.Doc();
        roots(copy);
        Y.applyUpdate(copy, Y.encodeStateAsUpdate(imported));
        try {
          const expected = { medium, lengthM: lengthM === 0 ? 0 : lengthM };
          expect(connectionPhysics(first(canonicalizeBoard(board).connections))).toEqual(expected);
          expect(connectionPhysics(documentSnapshot(copy).links.wire ?? {})).toEqual(expected);
          expect(Object.is(documentSnapshot(copy).links.wire?.lengthM, -0)).toBe(false);
          expect(canonicalBoardJson(simulationSnapshot(copy))).toBe(canonicalBoardJson(board));
          expect(canonicalBoardJson(board)).toContain(`"medium":"${medium}"`);
          expect(canonicalBoardJson(board)).toContain(`"lengthM":${expected.lengthM}`);
        } finally {
          source.destroy();
          imported.destroy();
          copy.destroy();
        }
      }
    }
  });

  it("rejects null, unknown or mistyped media and invalid lengths on every input route", () => {
    for (const [field, values] of [
      ["medium", badMedia],
      ["lengthM", badLengths],
    ] as const) {
      for (const value of values) {
        const board = physicsBoard();
        Object.assign(first(board.connections), { [field]: value });
        expect(() => canonicalizeBoard(board)).toThrow(/medium|length/i);
        expect(() => createDocument(board)).toThrow(/medium|length/i);
        const source = createDocument(physicsBoard());
        try {
          const file = exportDocument(source);
          const link = file.snapshot.links.wire;
          if (!link) throw Error("The wire is missing.");
          Object.assign(link, { [field]: value });
          expect(() => importDocument(file)).toThrow(/medium|length/i);
          roots(source).links.get("wire")?.set(field, value);
          expect(() => simulationSnapshot(source)).toThrow(/medium|length/i);
        } finally {
          source.destroy();
        }
      }
    }
  });

  it("validates physical fields even when a bad endpoint would remove the link", () => {
    const source = createDocument(physicsBoard());
    try {
      roots(source).links.get("wire")?.set("from", { node: "missing", port: "out" });
      roots(source).links.get("wire")?.set("medium", null);
      expect(() => simulationSnapshot(source)).toThrow(/medium/i);
    } finally {
      source.destroy();
    }
  });

  it("retains all eight regions on parts and zones", () => {
    for (const region of REGION_IDS) {
      const board = physicsBoard();
      first(board.parts).props.region = region;
      first(board.zones).props.region = region;
      const source = createDocument(board);
      const imported = importDocument(exportDocument(source));
      try {
        expect(first(simulationSnapshot(imported).parts).props.region).toBe(region);
        expect(first(simulationSnapshot(imported).zones).props.region).toBe(region);
      } finally {
        source.destroy();
        imported.destroy();
      }
    }
  });

  it("rejects invalid part and zone regions before property filtering can remove them", () => {
    for (const kind of ["parts", "zones"] as const) {
      for (const value of badRegions) {
        const board = physicsBoard();
        first(board[kind]).props.region = value as PropertyValue;
        expect(() => canonicalizeBoard(board)).toThrow(/region/i);
        expect(() => createDocument(board)).toThrow(/region/i);
        const source = createDocument(physicsBoard());
        try {
          const id = kind === "parts" ? "a" : "region";
          const file = exportDocument(source);
          const node = file.snapshot.nodes[id];
          if (!node) throw Error("The test node is missing.");
          node.props.region = value;
          expect(() => importDocument(file)).toThrow(/region/i);
          const props = roots(source).nodes.get(id)?.get("props") as Y.Map<unknown>;
          props.set("region", value);
          expect(() => simulationSnapshot(source)).toThrow(/region/i);
        } finally {
          source.destroy();
        }
      }
    }
  });

  it("checks authored regions before defaults and checks the merged properties", () => {
    const board = physicsBoard();
    first(board.parts).props.region = null as unknown as PropertyValue;
    expect(() => canonicalizeBoard(board, { "svc.api.fast": { region: "eu-west" } })).toThrow(
      /region/i,
    );
    delete first(board.parts).props.region;
    for (const region of badRegions) {
      expect(() =>
        canonicalizeBoard(board, { "svc.api.fast": { region: region as PropertyValue } }),
      ).toThrow(/region/i);
    }
    expect(
      first(canonicalizeBoard(board, { "svc.api.fast": { region: "eu-west" } }).parts).props.region,
    ).toBe("eu-west");
    expect(Object.hasOwn(first(canonicalizeBoard(board).parts).props, "region")).toBe(false);
    expect(() => assertRegion({})).not.toThrow();
  });
});
