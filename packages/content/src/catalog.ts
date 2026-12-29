import { type CorePack, LAB_ONLY_PARTS, type LevelSpec, type PartCatalog } from "@cogore/schema";

type Catalogs = Pick<CorePack, "catalog" | "workQueueV2Catalog">;
const queueRoles = new Set<string>(
  LAB_ONLY_PARTS.filter(([, scope]) => scope === "workQueueV2").map(([id]) => id),
);

/** Native pack construction also checks the full fixed base and each V2 definition. */
export function validatePackCatalogs(core: Catalogs): void {
  if (core.catalog.version !== "1") throw new Error("The base catalog version must be 1.");
  for (const [id, part] of Object.entries(core.catalog.parts))
    if (id !== part.id || queueRoles.has(id))
      throw new Error("The base catalog contains an invalid part identity.");
  const queue = core.workQueueV2Catalog;
  if (!queue) return;
  if (!queue.version || queue.version === core.catalog.version)
    throw new Error("The V2 queue catalog needs its own version.");
  const entries = Object.entries(queue.parts);
  if (
    entries.length !== queueRoles.size ||
    entries.some(([id, part]) => !queueRoles.has(id) || part.id !== id || id in core.catalog.parts)
  )
    throw new Error("The V2 queue catalog must contain exactly its six role definitions.");
}

/** The checked authored source selects resources. A board cannot select another catalog. */
export function catalogForLevel(core: Catalogs, level: LevelSpec): PartCatalog {
  validatePackCatalogs(core);
  if (
    level.lab?.kind === "workQueue" &&
    level.lab.source.schema !== 1 &&
    level.lab.source.schema !== 2
  )
    throw new Error(`The queue model is not supported: ${level.id}`);
  const catalog =
    level.lab?.kind === "workQueue" && level.lab.source.schema === 2
      ? core.workQueueV2Catalog
      : core.catalog;
  if (!catalog) throw new Error(`The V2 queue catalog is missing: ${level.id}`);
  if (level.given.catalogVersion !== catalog.version)
    throw new Error(`The level catalog identity does not match: ${level.id}`);
  return catalog;
}
