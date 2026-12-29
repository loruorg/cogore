import type { BoardMap, ZoneType } from "@cogore/schema";
import { assertRegion } from "./physics";

export const ZONE_KINDS = [
  "zone.die",
  "zone.core",
  "zone.numa",
  "zone.datacenter",
  "zone.row",
  "zone.rack",
  "zone.power",
  "zone.region",
  "zone.az",
  "zone.vpc",
  "zone.host",
] as const satisfies readonly ZoneType[];

export function isZoneKind(value: string): value is ZoneType {
  return (ZONE_KINDS as readonly string[]).includes(value);
}

export function assertBoardMap(value: unknown): asserts value is BoardMap | undefined {
  if (value === undefined) return;
  if (
    value === null ||
    typeof value !== "object" ||
    Array.isArray(value) ||
    Object.keys(value).length !== 1 ||
    !Object.hasOwn(value, "projection") ||
    (value as Record<string, unknown>).projection !== "equirectangular"
  )
    throw new TypeError("The board map needs an equirectangular projection.");
}

export function assertCoordinates(props: Readonly<Record<string, unknown>>): void {
  const hasLat = Object.hasOwn(props, "lat"),
    hasLon = Object.hasOwn(props, "lon");
  if (!hasLat && !hasLon) return;
  if (
    !hasLat ||
    !hasLon ||
    typeof props.lat !== "number" ||
    typeof props.lon !== "number" ||
    !Number.isFinite(props.lat) ||
    !Number.isFinite(props.lon) ||
    props.lat < -90 ||
    props.lat > 90 ||
    props.lon < -180 ||
    props.lon > 180
  )
    throw new TypeError("Latitude and longitude need a finite, bounded pair.");
}

interface PlacementNode {
  id: string;
  type: string;
  parent?: string | null;
  props: Readonly<Record<string, unknown>>;
}

export function assertPlacement(
  parts: readonly PlacementNode[],
  zones: readonly PlacementNode[],
): void {
  const powers = new Set(zones.filter((zone) => zone.type === "zone.power").map((zone) => zone.id));
  const racks = new Set(zones.filter((zone) => zone.type === "zone.rack").map((zone) => zone.id));
  for (const node of [...parts, ...zones]) {
    assertRegion(node.props ?? {});
    if (node.parent && powers.has(node.parent))
      throw new TypeError("A power overlay cannot contain parts or zones.");
  }
  for (const part of parts) assertCoordinates(part.props ?? {});
  for (const zone of zones) {
    const props = zone.props ?? {};
    const feeds = props.feeds;
    if (zone.type === "zone.power") {
      if (
        !Array.isArray(feeds) ||
        feeds.length === 0 ||
        feeds.length > 500 ||
        new Set(feeds).size !== feeds.length ||
        feeds.some((id) => typeof id !== "string" || !racks.has(id))
      )
        throw new TypeError("Power feeds need 1 to 500 unique rack IDs.");
    } else if (Object.hasOwn(props, "feeds")) {
      throw new TypeError("Only a power overlay has a rack feed list.");
    }
  }
}
