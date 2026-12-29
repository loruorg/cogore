import { describe, expect, it } from "vitest";
import en from "../../../../../packages/i18n/messages/en.json";
import { CLIENT_FIGURE_KINDS, clientMessage } from "../../../client-messages.mjs";
import { CONCEPT_FIGURES } from "./concepts";
import { chapterFigure, levelFigure } from "./kinds";
import { figureTexts } from "./texts";

const client = new Set<string>(CLIENT_FIGURE_KINDS);
const chapters = [
  "one-machine",
  "caching",
  "many-machines",
  "queues",
  "failure",
  "copies",
  "partitions",
  "planet",
];

describe("client figure words", () => {
  it("keep every kind that an island can draw", () => {
    const drawn = new Set<string>(["failed", "stages"]);
    for (const id of chapters) {
      const kind = chapterFigure(id);
      if (kind) drawn.add(kind);
    }
    const concepts = [...Object.keys(CONCEPT_FIGURES), "unknown"];
    for (const world of ["signal", "light", "metal", "fabric"])
      for (const span of [undefined, "node", "chip", "rack", "datacenter", "region", "planet"])
        for (const concept of concepts) {
          const kind = levelFigure(world, span, [concept]);
          if (kind) drawn.add(kind);
        }
    expect([...drawn].filter((kind) => !client.has(kind))).toEqual([]);
  });

  it("keep the island words and drop the others", () => {
    const keys = Object.keys(en);
    const kept = keys.filter((key) => key.startsWith("figures.") && clientMessage(key));
    expect(kept.length).toBeGreaterThan(0);
    expect(keys.filter((key) => !key.startsWith("figures.")).every(clientMessage)).toBe(true);
    expect(clientMessage("figures.hitpath.semantic-cache.title")).toBe(false);
    expect(clientMessage("figures.notfound.alt")).toBe(false);
    const t = (key: string) => {
      expect(clientMessage(key), key).toBe(true);
      return key;
    };
    for (const kind of CLIENT_FIGURE_KINDS) figureTexts(kind as never, t as never);
  });
});
