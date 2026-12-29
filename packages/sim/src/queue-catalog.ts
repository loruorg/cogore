import {
  LAB_ONLY_PARTS,
  type LevelSpec,
  type PartCatalog,
  PartCatalogSchema,
} from "@cogore/schema";
import * as v from "valibot";

/** The loaded challenge supplies the six V2 definitions. Native checks all role fields. */
export function queueCatalogJson(level: LevelSpec, version: string, catalog?: PartCatalog): string {
  if (level.lab?.kind !== "workQueue" || level.lab.source.schema !== 2 || !catalog)
    throw new Error("The V2 queue catalog is required.");
  const parsed = v.parse(PartCatalogSchema, catalog) as PartCatalog;
  const roles = LAB_ONLY_PARTS.filter(([, scope]) => scope === "workQueueV2");
  if (
    parsed.version !== version ||
    parsed.version !== level.given.catalogVersion ||
    Object.keys(parsed.parts).length !== roles.length ||
    roles.some(([id]) => parsed.parts[id]?.id !== id)
  )
    throw new Error("The V2 queue catalog does not match its source.");
  const encoded = JSON.stringify(catalog);
  if (new TextEncoder().encode(encoded).byteLength > 64 * 1024)
    throw new Error("The V2 queue catalog is too large.");
  return encoded;
}
