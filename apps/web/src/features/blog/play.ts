import { corePath } from "../../lib/core-path";
import { readLevelMap } from "../../lib/map-content";

let href: string | undefined;
/** The first level of the core path. Reading the level map is slow, so each build reads it once. */
export function firstLevelHref(): string {
  if (href) return href;
  const levels = readLevelMap();
  const first = corePath(new Set(levels.map((level) => level.id)))[0]?.levels[0] ?? levels[0]?.id;
  href = first ? `/play/${first}` : "/map";
  return href;
}
