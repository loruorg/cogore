import { catalogForLevel } from "@cogore/content";
import type { BuiltChallenge, CorePack, PartSpec } from "@cogore/schema";

/** List restore and each challenge receive parts from their checked authored stages. */
export function challengeCatalog(
  core: CorePack,
  challenges: readonly BuiltChallenge[],
): PartSpec[] {
  const selected = new Map<string, PartSpec>();
  for (const challenge of challenges)
    for (const { level } of challenge.spec.stages) {
      // A Path stage takes its parts from its own checked Path pack.
      if (level.lab?.kind === "path") continue;
      const types = new Set([
        ...level.limits.allowedParts,
        ...level.given.parts.map((part) => part.type),
      ]);
      for (const part of Object.values(catalogForLevel(core, level).parts))
        if (types.has(part.id)) selected.set(part.id, part);
    }
  return Array.from(selected.values());
}
