import type { BoardMap, BoardSnapshot } from "@cogore/schema";
import type * as Y from "yjs";

export const BOARD_SCHEMA_VERSION = 1;
export const MAX_BOARD_NODES = 500;
export const MAX_BOARD_LINKS = 1_500;
export const BOARD_ID_PATTERN = /^[0-9A-Za-z]{12}$/;

export type BoardNodeKind = "part" | "zone" | "note";
export type PortSide = "top" | "right" | "bottom" | "left";
export type RoutingMode = "trace" | "orthogonal" | "direct";
export type ZoneKind = BoardSnapshot["zones"][number]["type"];
export type CanonicalPart = BoardSnapshot["parts"][number];
export type CanonicalConnection = BoardSnapshot["connections"][number];
export type CanonicalZone = BoardSnapshot["zones"][number];
export type Point = { x: number; y: number };

export interface BoardMeta {
  schema: number;
  title: string;
  levelId: string | null;
  stageId: string | null;
  seed: string;
  createdAt: string;
  routing: RoutingMode;
  catalogVersion: string;
  priceTable: string;
  map?: BoardMap;
  [key: string]: unknown;
}

export interface BoardNodeBase {
  kind: BoardNodeKind;
  type: string;
  x: number;
  y: number;
  w?: number;
  h?: number;
  parent: string | null;
  z: string;
  locked: boolean;
  v: number;
}

/** Unknown fields stay in the document during additive migrations. */
export interface BoardNodeFields extends BoardNodeBase {
  label: Y.Text;
  props: Y.Map<unknown>;
  portSides?: Y.Map<PortSide>;
  [key: string]: unknown;
}

export interface BoardLinkFields extends Omit<CanonicalConnection, "id"> {
  waypoints?: Point[];
  lane?: number;
  label?: Y.Text;
  [key: string]: unknown;
}

export type BoardNode = Y.Map<unknown>;
export type BoardLink = Y.Map<unknown>;

export interface BoardDocRoots {
  meta: Y.Map<unknown>;
  nodes: Y.Map<BoardNode>;
  links: Y.Map<BoardLink>;
}

/** The export includes display records so notes and routes survive an import. */
export interface BoardFile {
  schema: number;
  catalogVersion: string;
  snapshot: BoardDocumentSnapshot;
}

export interface BoardDocumentSnapshot {
  meta: BoardMeta;
  nodes: Record<string, BoardNodeSnapshot>;
  links: Record<string, BoardLinkSnapshot>;
}

export interface BoardNodeSnapshot extends BoardNodeBase {
  label: string;
  /** Keep newer property shapes here. Catalog validation checks simulation props later. */
  props: Record<string, unknown>;
  portSides?: Record<string, PortSide>;
  [key: string]: unknown;
}

export interface BoardLinkSnapshot extends Omit<CanonicalConnection, "id"> {
  waypoints?: Point[];
  lane?: number;
  label?: string;
  [key: string]: unknown;
}

export interface IntegrityIssue {
  kind:
    | "missingNode"
    | "missingParent"
    | "containmentCycle"
    | "missingPort"
    | "unknownType"
    | "newerSchema";
  nodeId?: string;
  linkId?: string;
  repaired: boolean;
  textKey: string;
}

export interface MigrationResult {
  fromVersion: number;
  toVersion: number;
  readOnly: boolean;
  issues: IntegrityIssue[];
}
