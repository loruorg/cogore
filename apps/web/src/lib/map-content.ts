import type { MapLevel } from "../features/map/LevelMap";
import { readContent } from "./content";
import { readPathContent } from "./path-content";

const maps = new WeakMap<object, readonly MapLevel[]>();

/** Navigation uses checked page data. Each pack keeps its own execution resources. */
export function readLevelMap(): MapLevel[] {
  const { core, text } = readContent();
  let map = maps.get(core);
  if (!map) {
    map = levelRows(core, text);
    maps.set(core, map);
  }
  return [...map];
}

function levelRows(
  core: ReturnType<typeof readContent>["core"],
  text: ReturnType<typeof readContent>["text"],
): MapLevel[] {
  const rows = [
    ...Object.values(core.levels).map((level) => ({
      level,
      words: text.levels[level.spec.id],
    })),
    ...readPathContent(core),
  ];
  return rows.map(({ level: { spec }, words }) => ({
    id: spec.id,
    title: words?.title ?? spec.id,
    world: spec.world,
    order: spec.order,
    type: spec.type,
    difficulty: spec.difficulty,
    concepts: spec.concepts,
    brief: words?.brief ?? "",
    ...(spec.span ? { span: spec.span } : {}),
  }));
}
