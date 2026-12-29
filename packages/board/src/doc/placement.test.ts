import type { BoardSnapshot } from "@cogore/schema";
import { describe, expect, it } from "vitest";
import * as Y from "yjs";
import { canonicalizeBoard } from "../canonical";
import { assertBoardMap, ZONE_KINDS } from "../placement";
import {
  createDocument,
  documentSnapshot,
  exportDocument,
  importDocument,
  roots,
  simulationSnapshot,
} from "./document";

function board(): BoardSnapshot {
  return canonicalizeBoard({
    schema: 1,
    catalogVersion: "1",
    priceTable: "2026-10",
    connections: [],
    parts: [
      {
        id: "city",
        type: "client.web",
        x: 0,
        y: 0,
        parent: "rack",
        locked: false,
        props: { lat: 51.5074, lon: 180 },
      },
    ],
    zones: [
      {
        id: "dc",
        type: "zone.datacenter",
        x: 0,
        y: 0,
        w: 1000,
        h: 1000,
        parent: null,
        props: {},
        locked: false,
      },
      {
        id: "rack",
        type: "zone.rack",
        x: 0,
        y: 0,
        w: 100,
        h: 200,
        parent: "dc",
        props: {},
        locked: false,
      },
      ...["a", "b"].map((id) => ({
        id,
        type: "zone.power" as const,
        x: 0,
        y: 0,
        w: 1000,
        h: 1000,
        parent: "dc",
        props: { feeds: ["rack"] },
        locked: false,
      })),
    ],
  });
}

describe("span placement documents", () => {
  it("keeps all new zones, coordinates and both feeds through import and CRDT updates", () => {
    const input = board();
    for (const type of ZONE_KINDS.filter(
      (type) => !["zone.power", "zone.datacenter", "zone.rack"].includes(type),
    )) {
      input.zones.push({
        id: type.replace(".", "-"),
        type,
        x: 0,
        y: 0,
        w: 100,
        h: 100,
        parent: null,
        props: {},
        locked: false,
      });
    }
    const source = createDocument(input, { map: { projection: "equirectangular" } });
    const imported = importDocument(exportDocument(source));
    const replica = new Y.Doc();
    try {
      replica.getMap("meta");
      replica.getMap("nodes");
      replica.getMap("links");
      Y.applyUpdate(replica, Y.encodeStateAsUpdate(imported));
      expect(documentSnapshot(replica).meta.map).toEqual({ projection: "equirectangular" });
      expect(simulationSnapshot(replica)).toEqual(canonicalizeBoard(input));
      expect(simulationSnapshot(replica).zones).toHaveLength(12);
      expect(Object.hasOwn(simulationSnapshot(replica), "map")).toBe(false);
      expect(simulationSnapshot(replica).parts[0]?.props.lon).toBe(-180);
    } finally {
      source.destroy();
      imported.destroy();
      replica.destroy();
    }
  });

  it("rejects invalid maps before import without changing the source document", () => {
    const source = createDocument(board());
    try {
      const before = Y.encodeStateAsUpdate(source);
      for (const map of [
        null,
        {},
        { projection: "mercator" },
        { projection: "equirectangular", zoom: 1 },
      ]) {
        const file = exportDocument(source);
        file.snapshot.meta.map = map as never;
        expect(() => importDocument(file)).toThrow(/projection/);
        expect(Y.encodeStateAsUpdate(source)).toEqual(before);
      }
      expect(() => assertBoardMap(undefined)).not.toThrow();
    } finally {
      source.destroy();
    }
  });

  it("rejects unknown, duplicate and non-rack feeds and power containment", () => {
    const source = createDocument(board());
    try {
      for (const feeds of [
        [],
        ["rack", "rack"],
        ["absent"],
        ["dc"],
        ["a"],
        Array(501).fill("rack"),
        "rack",
      ]) {
        const file = exportDocument(source);
        const power = file.snapshot.nodes.a;
        if (!power) throw new Error("Missing feed fixture.");
        power.props.feeds = feeds;
        expect(() => importDocument(file)).toThrow(/feeds/);
      }
      const file = exportDocument(source);
      const rack = file.snapshot.nodes.rack;
      if (!rack) throw new Error("Missing rack fixture.");
      rack.parent = "a";
      expect(() => importDocument(file)).toThrow(/contain/);
    } finally {
      source.destroy();
    }
  });

  it("does not remove malformed physical coordinates from the simulation projection", () => {
    const source = createDocument(board());
    try {
      const city = roots(source).nodes.get("city");
      const props = city?.get("props") as Y.Map<unknown>;
      props.set("lat", { invalid: true });
      props.set("lon", { invalid: true });
      expect(() => simulationSnapshot(source)).toThrow(/Latitude/);
    } finally {
      source.destroy();
    }
  });

  it("validates coordinate bounds before rounding and adds no catalog location", () => {
    for (const props of [
      { lat: 90.0000001, lon: 0 },
      { lat: 0, lon: 180.0000001 },
      { lat: 0 },
      { lon: 0 },
      { lat: NaN, lon: 0 },
    ]) {
      const input = board();
      const city = input.parts[0];
      if (!city) throw new Error("Missing city fixture.");
      city.props = props as Record<string, number>;
      expect(() => canonicalizeBoard(input)).toThrow(/Latitude/);
    }
    const input = board();
    const city = input.parts[0];
    if (!city) throw new Error("Missing city fixture.");
    city.props = {};
    expect(
      canonicalizeBoard(input, { "client.web": { lat: 20, lon: 30 } }).parts[0]?.props,
    ).toEqual({});
  });
});
