import { LAB_ONLY_PARTS, type LevelSpec, type PartSpec, type PriceTable } from "@cogore/schema";
import type { SimWorker } from "@cogore/sim/api";

/** Catalog definitions always come from the loaded content pack, never saved progress. */
export async function loadChallengeStage(
  api: Pick<SimWorker, "load">,
  level: LevelSpec,
  price: PriceTable,
  catalog?: PartSpec[],
) {
  if (level.lab?.kind !== "workQueue" || level.lab.source.schema !== 2)
    return api.load(level, price, level.given.catalogVersion);
  const roles = LAB_ONLY_PARTS.filter(([, scope]) => scope === "workQueueV2");
  const parts = Object.fromEntries(
    roles.map(([id]) => {
      const matches = catalog?.filter((part) => part.id === id) ?? [];
      const part = matches[0];
      if (matches.length !== 1 || !part) throw new Error("challenge.unavailable");
      return [id, part];
    }),
  );
  return api.load(level, price, level.given.catalogVersion, {
    version: level.given.catalogVersion,
    parts,
  });
}
