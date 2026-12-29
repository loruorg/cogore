import type { FigureKind } from "@cogore/figures";
import { BRIEF_CONCEPT_FIGURES, CONCEPT_FIGURES } from "./concepts";

const chapters: Record<string, FigureKind> = {
  "one-machine": "one-machine",
  caching: "caching",
  "many-machines": "many-machines",
  queues: "queues",
  failure: "failure",
  copies: "copies",
  partitions: "partitions",
  planet: "planet",
};

/** The figure of a core path chapter, or null. */
export function chapterFigure(id: string): FigureKind | null {
  return chapters[id] ?? null;
}

/**
 * The figure in the brief of a level: the planet for Light levels. For Metal levels: the
 * chip die at the chip span and on memory levels of the node span, the server board on other
 * node levels, the rack at the rack span and the datacenter floor at the datacenter span.
 * Other levels show the concept figure of their first concept, when it has a brief figure.
 */
export function levelFigure(
  world: string,
  span?: string | undefined,
  concepts: readonly string[] = [],
): FigureKind | null {
  if (world === "light") return "planet";
  if (world !== "metal") {
    const kind = concepts[0] ? CONCEPT_FIGURES[concepts[0]] : undefined;
    return kind && BRIEF_CONCEPT_FIGURES.has(kind) ? kind : null;
  }
  if (span === "rack") return "rack";
  if (span === "datacenter") return "datacenter";
  if (span === "chip" || concepts.includes("memory-hierarchy")) return "chip";
  return "one-machine";
}

/**
 * The figure on a level page (`/l/{id}`): the brief figure of `/play`, else the figure of the
 * level's first concept. A read page has room for it, and no hot path to keep light.
 */
export function readFigure(
  world: string,
  span?: string | undefined,
  concepts: readonly string[] = [],
): FigureKind | null {
  return (
    levelFigure(world, span, concepts) ??
    (concepts[0] ? (CONCEPT_FIGURES[concepts[0]] ?? null) : null)
  );
}
