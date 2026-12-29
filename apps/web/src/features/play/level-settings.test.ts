import { existsSync, readdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import type {
  BoardCheckpoint,
  BoardSnapshot,
  LevelSpec,
  LevelText,
  PartCatalog,
  PartSpec,
} from "@cogore/schema";
import { expect, test } from "vitest";
import { tuneKnobs } from "./Knob";
import { levelSettings } from "./level-settings";
import { solutionSettings } from "./solution-settings.server";

const content = resolve("packages/content");
const root = resolve(content, "levels");
const read = <T>(file: string): T => JSON.parse(readFileSync(file, "utf8"));
const catalog: PartCatalog = { version: "1", parts: {} };
const parts = resolve(content, "catalog/parts");
for (const file of readdirSync(parts).filter((name) => name.endsWith(".json"))) {
  const spec = read<PartSpec>(resolve(parts, file));
  catalog.parts[spec.id] = spec;
}
function getPart(type: string) {
  const spec = catalog.parts[type];
  if (!spec) throw new Error(`Missing part ${type} in the catalog.`);
  return spec;
}

function hints(level: LevelSpec) {
  return read<LevelText>(resolve(content, "text/en/levels", level.world, `${level.id}.json`)).hints;
}

test("the Two boxes database starts with sizing controls only", () => {
  const level = read<LevelSpec>(resolve(root, "signal/signal-02.json"));
  const { testedSettings } = solutionSettings(level, catalog, root);
  const db = getPart("db.postgres");
  expect(levelSettings(level, hints(level), db, testedSettings[db.id])).toEqual([
    "vcpu",
    "ramGb",
    "replicas",
  ]);
  expect(levelSettings(level, ["Change the backup interval.", "", ""], db)).toContain(
    "backupIntervalS",
  );
});

test("a cache with writes and a freshness target shows invalidation even at its default", () => {
  const level = read<LevelSpec>(resolve(root, "cache/cache-06.json"));
  const cache = getPart("cache.local");
  expect(levelSettings(level, ["", "", ""], cache)).toContain("invalidateOnWrite");
  for (const row of level.traffic.classes) row.readRatio = 1;
  expect(levelSettings(level, ["", "", ""], cache)).not.toContain("invalidateOnWrite");
});

test("all published solution edits are reachable on the first inspector page, including wave changes", () => {
  const missing = new Set<string>();
  let checked = 0;
  for (const world of readdirSync(root, { withFileTypes: true })) {
    if (!world.isDirectory()) continue;
    const folder = resolve(root, world.name);
    for (const file of readdirSync(folder).filter((name) => /^[^.]+\.json$/.test(name))) {
      const level = read<LevelSpec>(resolve(folder, file));
      // Path boards have their own build choices. Answers have no part inspector.
      if (level.lab?.kind === "path" || !["build", "fix", "survive", "tune"].includes(level.type))
        continue;
      const { testedSettings, suggestedParts } = solutionSettings(level, catalog, root);
      const tray = new Set([...level.limits.allowedParts, ...suggestedParts]);
      const clues = hints(level);
      checked++;
      for (const { board } of [level.reference, ...level.alternatives]) {
        const file = resolve(folder, board);
        const fixture = file.replace(/\.json$/, ".run.json");
        const boards = [read<BoardSnapshot>(file)];
        if (existsSync(fixture)) {
          for (const point of read<{ checkpoints?: BoardCheckpoint[] }>(fixture).checkpoints ?? [])
            boards.push(point.board);
        }
        for (const solution of boards) {
          for (const part of solution.parts) {
            const initial = level.given.parts.find((p) => p.id === part.id && p.type === part.type);
            if (!initial && !tray.has(part.type)) missing.add(`${level.id}: add ${part.type}`);
            const spec = getPart(part.type);
            const tested = testedSettings[part.type];
            const knobs = tuneKnobs(level, part.id, (type) => catalog.parts[type], tested);
            const primary = level.tuneControls ? knobs : levelSettings(level, clues, spec, tested);
            for (const key of new Set([
              ...Object.keys(initial?.props ?? {}),
              ...Object.keys(part.props),
            ])) {
              const prop = spec.props[key];
              if (!prop?.editable) continue;
              const from = initial?.props[key] ?? prop.default;
              const to = part.props[key] ?? prop.default;
              if (JSON.stringify(from) === JSON.stringify(to)) continue;
              if (!primary?.includes(key) || (knobs && !knobs.includes(key)))
                missing.add(`${level.id}: ${part.id}.${key}`);
            }
          }
        }
      }
    }
  }
  expect(checked).toBeGreaterThan(190);
  expect([...missing]).toEqual([]);
});
