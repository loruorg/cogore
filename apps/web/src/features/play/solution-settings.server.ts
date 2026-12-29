import { existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { isDeepStrictEqual } from "node:util";
import type { BoardCheckpoint, BoardSnapshot, LevelSpec, PartCatalog } from "@cogore/schema";

/**
 * The public pack omits the solution boards. At page build time keep the names
 * of settings that differ from the starting part or a newly placed part's defaults.
 * Group by type so the same controls work on replacements with player-created IDs.
 */
export function solutionSettings(
  level: LevelSpec,
  catalog: PartCatalog,
  directory = resolve("../../packages/content/levels"),
) {
  if (level.lab?.kind === "path" || !["build", "fix", "survive", "tune"].includes(level.type))
    return { testedSettings: {}, suggestedParts: [] };
  // An older content pack can hold a level that has left the repository.
  if (!existsSync(resolve(directory, level.world, `${level.id}.json`)))
    return { testedSettings: {}, suggestedParts: [] };
  const changes = new Map<string, Set<string>>();
  const additions = new Set<string>();
  const compare = (board: BoardSnapshot) => {
    for (const part of board.parts) {
      const spec = catalog.parts[part.type];
      if (!spec) continue;
      const original = level.given.parts.find(
        (item) => item.id === part.id && item.type === part.type,
      );
      // An empty allow list permits new parts, but supplies no tray buttons.
      if (
        !original &&
        level.limits.allowedParts.length === 0 &&
        !level.limits.bannedParts.includes(part.type)
      )
        additions.add(part.type);
      for (const [key, prop] of Object.entries(spec.props)) {
        if (!prop.editable) continue;
        const before = original?.props[key] ?? prop.default;
        if (isDeepStrictEqual(before, part.props[key] ?? prop.default)) continue;
        const keys = changes.get(part.type) ?? new Set<string>();
        keys.add(key);
        changes.set(part.type, keys);
      }
    }
  };
  for (const { board } of [level.reference, ...level.alternatives]) {
    if (!/^\.\/[a-z0-9-]+\.(ref|alt\d*)\.json$/.test(board))
      throw new Error(`Check the solution file name for ${level.id}.`);
    const file = resolve(directory, level.world, board);
    compare(JSON.parse(readFileSync(file, "utf8")));
    const fixture = file.replace(/\.json$/, ".run.json");
    if (level.survive && existsSync(fixture)) {
      const run: { checkpoints: BoardCheckpoint[] } = JSON.parse(readFileSync(fixture, "utf8"));
      for (const step of run.checkpoints) compare(step.board);
    }
  }
  return {
    testedSettings: Object.fromEntries([...changes].map(([type, keys]) => [type, [...keys]])),
    suggestedParts: [...additions],
  };
}
