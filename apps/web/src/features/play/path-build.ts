import {
  type BoardModel,
  LOCAL,
  linkRecord,
  nodeRecord,
  partName,
  pathValueName,
  roots,
} from "@cogore/board";
import type {
  BoardSnapshot,
  PartSpec,
  PathSpec,
  PriceTable,
  PropertyValue,
  RouteBinding,
} from "@cogore/schema";

type Link = BoardSnapshot["connections"][number];
type Part = BoardSnapshot["parts"][number];
type Zone = BoardSnapshot["zones"][number];

/** What one knob value sets in the run. Absent fields keep the level value. */
export interface KnobSetting {
  routes?: RouteBinding[];
  workload?: unknown;
  detectPs?: string;
  layout?: string;
  checkpointIntervalSteps?: number;
  checkpointMode?: "sync" | "async";
  writeBytesPerSecond?: number;
}
export interface PathKnob {
  /** A given part or zone. */
  owner: string;
  prop: string;
  values: Record<string, KnobSetting>;
}
export interface SettingPrice {
  partType: string;
  prop?: string;
  value: string;
  usdPerMonth: number;
}
/** The `build` record of a Path board policy (Build choices). */
export interface PathBuildPolicy {
  optionalParts?: string[];
  optionalConnections?: string[];
  candidateConnections?: { connection: Link; segmentId: string; length: string }[];
  routes?: { slot: string; routeIds: string[] }[];
  knobs?: PathKnob[];
  prices?: SettingPrice[];
}

/** The text key of a property value, as the engine reads it. Integers have no point. */
export function valueKey(value: PropertyValue | undefined): string | undefined {
  if (value === undefined) return undefined;
  if (typeof value === "string") return value;
  if (typeof value === "boolean") return String(value);
  if (Array.isArray(value)) return value.join(",");
  return Number.isInteger(value) ? value.toFixed(0) : String(value);
}

/** A key value back in the type of the given value. */
function typedValue(key: string, like: PropertyValue | undefined): PropertyValue {
  if (typeof like === "number" && Number.isFinite(Number(key))) return Number(key);
  if (typeof like === "boolean") return key === "true";
  if (Array.isArray(like)) return key ? key.split(",") : [];
  return key;
}

const sameEnds = (a: Link, b: Link) =>
  a.from.node === b.from.node &&
  a.from.port === b.from.port &&
  a.to.node === b.to.node &&
  a.to.port === b.to.port;

function ownerOf(board: BoardSnapshot, id: string): Part | Zone | undefined {
  return board.parts.find((part) => part.id === id) ?? board.zones.find((zone) => zone.id === id);
}

export interface BuildRow {
  id: string;
  present: boolean;
  /** False when a part at one end is gone. */
  ready: boolean;
}
export interface BuildState {
  parts: (BuildRow & { type: string })[];
  links: (BuildRow & { from: string; to: string; candidate: boolean })[];
  knobs: { knob: PathKnob; ownerType: string; value: string | undefined }[];
  /** Board links that are neither given nor a candidate. A test rejects them. */
  extra: string[];
}

/** The Build choices that the board shows now. The board is the only state. */
export function buildState(
  board: BoardSnapshot,
  baseline: BoardSnapshot,
  policy: PathBuildPolicy,
): BuildState {
  const present = new Set(board.parts.map((part) => part.id));
  const ready = (link: Link) => present.has(link.from.node) && present.has(link.to.node);
  const candidates = policy.candidateConnections ?? [];
  return {
    parts: (policy.optionalParts ?? []).flatMap((id) => {
      const part = baseline.parts.find((row) => row.id === id);
      return part ? [{ id, type: part.type, present: present.has(id), ready: true }] : [];
    }),
    links: [
      ...(policy.optionalConnections ?? []).flatMap((id) => {
        const link = baseline.connections.find((row) => row.id === id);
        if (!link) return [];
        return [
          {
            id,
            from: link.from.node,
            to: link.to.node,
            candidate: false,
            present: board.connections.some((row) => row.id === id),
            ready: ready(link),
          },
        ];
      }),
      ...candidates.map(({ connection }) => ({
        id: connection.id,
        from: connection.from.node,
        to: connection.to.node,
        candidate: true,
        present: board.connections.some(
          (row) => row.id === connection.id || sameEnds(row, connection),
        ),
        ready: ready(connection),
      })),
    ],
    knobs: (policy.knobs ?? []).map((knob) => {
      const owner = ownerOf(board, knob.owner) ?? ownerOf(baseline, knob.owner);
      return {
        knob,
        ownerType: owner?.type ?? "",
        value: valueKey(ownerOf(board, knob.owner)?.props[knob.prop]),
      };
    }),
    extra: board.connections
      .filter(
        (link) =>
          !baseline.connections.some((row) => row.id === link.id) &&
          !candidates.some(
            ({ connection }) => connection.id === link.id || sameEnds(link, connection),
          ),
      )
      .map((link) => link.id),
  };
}

/**
 * Lists longer than this show as groups and counts. Shorter lists keep one row for each
 * choice, so small boards look the same as before.
 */
export const LONG_LIST = 6;

export type PartGroupKind = "server" | "rail" | "kind";
export interface PartRow {
  row: BuildState["parts"][number];
  /** Server groups: the zone of the server. Rail groups: the rail number from 1. */
  place: string | number | undefined;
}
export interface PartGroup {
  kind: PartGroupKind;
  /** Part type, and the `configuration` value when the part has one. */
  type: string;
  configuration: string | undefined;
  rows: PartRow[];
}

/**
 * Optional parts in groups, for a large Build board. A part whose links reach the parts
 * of one zone serves that server (a top-of-rack switch). A part whose links reach the
 * same position in many zones serves a rail (GPU 3 of every server). Other parts group
 * by type and setting.
 */
export function partGroups(rows: BuildState["parts"], baseline: BoardSnapshot): PartGroup[] {
  const parts = new Map(baseline.parts.map((part) => [part.id, part]));
  // The position of a part among the parts of the same type in its zone.
  const position = new Map<string, number>();
  const seen = new Map<string, number>();
  for (const part of baseline.parts) {
    if (!part.parent) continue;
    const key = `${part.parent}\u0000${part.type}`;
    const at = seen.get(key) ?? 0;
    seen.set(key, at + 1);
    position.set(part.id, at);
  }
  const groups: PartGroup[] = [];
  for (const row of rows) {
    const part = parts.get(row.id);
    const configuration =
      typeof part?.props.configuration === "string" ? part.props.configuration : undefined;
    const ends = [
      ...new Set(
        baseline.connections.flatMap((link) =>
          link.from.node === row.id
            ? [link.to.node]
            : link.to.node === row.id
              ? [link.from.node]
              : [],
        ),
      ),
    ]
      .map((id) => parts.get(id))
      .filter((end): end is Part => Boolean(end?.parent && end.parent !== part?.parent));
    const zones = new Set(ends.map((end) => end.parent));
    const places = new Set(ends.map((end) => position.get(end.id)));
    let kind: PartGroupKind = "kind",
      place: string | number | undefined;
    if (ends.length > 1 && zones.size === 1) {
      kind = "server";
      place = ends[0]?.parent ?? undefined;
    } else if (ends.length > 1 && zones.size === ends.length && places.size === 1) {
      kind = "rail";
      place = (position.get(ends[0]?.id ?? "") ?? 0) + 1;
    }
    const type = row.type;
    let group = groups.find(
      (item) => item.kind === kind && item.type === type && item.configuration === configuration,
    );
    if (!group) {
      group = { kind, type, configuration, rows: [] };
      groups.push(group);
    }
    group.rows.push({ row, place });
  }
  for (const group of groups)
    if (group.kind === "rail")
      group.rows.sort((a, b) => Number(a.place ?? 0) - Number(b.place ?? 0));
  return groups;
}

/** A path board with more parts or links than this gets the rack and rail layout. */
export const LARGE_BOARD = { parts: 64, links: 256 } as const;
export const isLargeBoard = (board: BoardSnapshot): boolean =>
  board.parts.length > LARGE_BOARD.parts || board.connections.length > LARGE_BOARD.links;

export interface LayoutBox {
  x: number;
  y: number;
  w?: number;
  h?: number;
}
/** Board size of a part package, in board units. */
const PACKAGE = { w: 144, h: 88 } as const;
const LAYOUT = { pad: 24, top: 40, gap: 40, rowGap: 80, margin: 40, leafGap: 120 } as const;

/**
 * A display layout for a large board with server zones. Each server is a row, and part k
 * of each server is in column k. A part that serves one server (a top-of-rack switch) is
 * at the end of its row. A part that serves the same place in each server (a rail switch)
 * is under its column. The other parts (spines) are in a row under the rails. Positions do
 * not change a run: the engine restores the given positions before it compares a board.
 * Null when the board does not have this form.
 */
export function rackRailLayout(board: BoardSnapshot): Map<string, LayoutBox> | null {
  const servers = board.zones.filter(
    (zone) =>
      zone.type === "zone.host" && board.parts.filter((part) => part.parent === zone.id).length > 1,
  );
  if (servers.length < 2) return null;
  const serverIds = new Set(servers.map((zone) => zone.id));
  const members = new Map(
    servers.map((zone) => [zone.id, board.parts.filter((part) => part.parent === zone.id)]),
  );
  const columns = new Map<string, number>();
  const places = new Map<string, string>();
  for (const rows of members.values()) {
    const count = new Map<string, number>();
    rows.forEach((part, column) => {
      columns.set(part.id, column);
      const at = count.get(part.type) ?? 0;
      count.set(part.type, at + 1);
      places.set(part.id, `${part.type}\u0000${at}`);
    });
  }
  // Only server rows and the zones around them have a place in this layout.
  const around = new Set<string>();
  for (const zone of servers) {
    let parent = zone.parent;
    while (parent && !around.has(parent)) {
      around.add(parent);
      parent = board.zones.find((row) => row.id === parent)?.parent ?? null;
    }
  }
  if (board.zones.some((zone) => !serverIds.has(zone.id) && !around.has(zone.id))) return null;
  const outside = board.parts.filter((part) => !part.parent || !serverIds.has(part.parent));
  const rack = new Map<string, string[]>();
  const rail = new Map<number, string[]>();
  const other: string[] = [];
  for (const part of outside) {
    const ends = [
      ...new Set(
        board.connections.flatMap((link) =>
          link.from.node === part.id
            ? [link.to.node]
            : link.to.node === part.id
              ? [link.from.node]
              : [],
        ),
      ),
    ].filter((id) => columns.has(id));
    const zones = new Set(
      ends.map((id) => board.parts.find((row) => row.id === id)?.parent ?? undefined),
    );
    const same = new Set(ends.map((id) => places.get(id)));
    const zone = [...zones][0];
    if (ends.length > 1 && zones.size === 1 && zone)
      rack.set(zone, [...(rack.get(zone) ?? []), part.id]);
    else if (ends.length > 1 && zones.size === ends.length && same.size === 1) {
      const column = columns.get(ends[0] ?? "") ?? 0;
      rail.set(column, [...(rail.get(column) ?? []), part.id]);
    } else other.push(part.id);
  }
  if (rack.size === 0 && rail.size === 0) return null;
  const outer = board.zones.filter((zone) => around.has(zone.id));
  const top = outer.length ? Math.min(...outer.map((zone) => zone.y)) : 0;
  const left = outer.length ? Math.min(...outer.map((zone) => zone.x)) : 0;
  const x0 = left + LAYOUT.margin,
    y0 = top + LAYOUT.margin + LAYOUT.top;
  const width = Math.max(...[...members.values()].map((rows) => rows.length));
  const zoneW = LAYOUT.pad * 2 + width * PACKAGE.w + (width - 1) * LAYOUT.gap;
  const zoneH = LAYOUT.top + PACKAGE.h + LAYOUT.pad;
  const columnX = (column: number) => x0 + LAYOUT.pad + column * (PACKAGE.w + LAYOUT.gap);
  const boxes = new Map<string, LayoutBox>();
  let right = x0 + zoneW,
    bottom = y0;
  servers.forEach((zone, row) => {
    const y = y0 + row * (zoneH + LAYOUT.rowGap);
    boxes.set(zone.id, { x: x0, y, w: zoneW, h: zoneH });
    for (const part of members.get(zone.id) ?? [])
      boxes.set(part.id, { x: columnX(columns.get(part.id) ?? 0), y: y + LAYOUT.top });
    (rack.get(zone.id) ?? []).forEach((id, at) => {
      const x = x0 + zoneW + LAYOUT.leafGap + at * (PACKAGE.w + LAYOUT.gap);
      boxes.set(id, { x, y: y + LAYOUT.top });
      right = Math.max(right, x + PACKAGE.w);
    });
    bottom = y + zoneH;
  });
  const last = bottom;
  if (rail.size) {
    const y = last + LAYOUT.rowGap;
    for (const [column, ids] of rail)
      for (const [at, id] of ids.entries())
        boxes.set(id, { x: columnX(column), y: y + at * (PACKAGE.h + 48) });
    bottom = y + Math.max(...[...rail.values()].map((ids) => ids.length)) * (PACKAGE.h + 48) - 48;
  }
  // The other parts (spines) fill the corner under the server leaves and beside the rail
  // leaves, so that their links do not cross the rows.
  if (other.length) {
    const across = Math.ceil(Math.sqrt(other.length));
    const x = x0 + zoneW + LAYOUT.leafGap,
      y = last + LAYOUT.rowGap;
    other.forEach((id, at) => {
      const box = {
        x: x + (at % across) * (PACKAGE.w + LAYOUT.gap),
        y: y + Math.floor(at / across) * (PACKAGE.h + LAYOUT.gap),
      };
      boxes.set(id, box);
      right = Math.max(right, box.x + PACKAGE.w);
      bottom = Math.max(bottom, box.y + PACKAGE.h);
    });
  }
  // The zones around the servers hold the whole layout.
  for (const zone of outer)
    boxes.set(zone.id, {
      x: x0 - LAYOUT.margin,
      y: y0 - LAYOUT.margin - LAYOUT.top,
      w: right - x0 + LAYOUT.margin * 2,
      h: bottom - y0 + LAYOUT.margin * 2 + LAYOUT.top,
    });
  return boxes;
}

/** The board with the positions of a layout. Parts and zones that it does not name stay. */
export function withLayout(
  board: BoardSnapshot,
  boxes: ReadonlyMap<string, LayoutBox>,
): BoardSnapshot {
  return {
    ...board,
    parts: board.parts.map((part) => {
      const box = boxes.get(part.id);
      return box ? { ...part, x: box.x, y: box.y } : part;
    }),
    zones: board.zones.map((zone) => {
      const box = boxes.get(zone.id);
      return box ? { ...zone, x: box.x, y: box.y, w: box.w ?? zone.w, h: box.h ?? zone.h } : zone;
    }),
  };
}

/** Keep or remove many optional parts in one change. */
export function setPartsPresent(
  board: BoardSnapshot,
  baseline: BoardSnapshot,
  ids: readonly string[],
  present: boolean,
): BoardSnapshot {
  return ids.reduce((next, id) => setPartPresent(next, baseline, id, present), board);
}

/** Route slot counts for a long route list: routed, with a backup, and with no route. */
export function routeSummary(slots: ReturnType<typeof routeStatus>): {
  total: number;
  routed: number;
  backup: number;
  missing: number;
} {
  let routed = 0,
    backup = 0;
  for (const slot of slots) {
    if (slot.routes.some((row) => row.state === "used")) routed++;
    if (slot.routes.some((row) => row.state === "backup")) backup++;
  }
  return { total: slots.length, routed, backup, missing: slots.length - routed };
}

const sorted = (board: BoardSnapshot): BoardSnapshot => ({
  ...board,
  parts: [...board.parts].sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0)),
  connections: [...board.connections].sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0)),
});

/** Keep or remove an optional part. A removed part takes its links with it. */
export function setPartPresent(
  board: BoardSnapshot,
  baseline: BoardSnapshot,
  id: string,
  present: boolean,
): BoardSnapshot {
  const has = board.parts.some((part) => part.id === id);
  if (present === has) return board;
  if (!present)
    return {
      ...board,
      parts: board.parts.filter((part) => part.id !== id),
      connections: board.connections.filter((link) => link.from.node !== id && link.to.node !== id),
    };
  const part = baseline.parts.find((row) => row.id === id);
  if (!part) return board;
  const parts = new Set([...board.parts.map((row) => row.id), id]);
  // The given links of the part come back when the other end is on the board.
  const links = baseline.connections.filter(
    (link) =>
      (link.from.node === id || link.to.node === id) &&
      parts.has(link.from.node) &&
      parts.has(link.to.node) &&
      !board.connections.some((row) => row.id === link.id),
  );
  return sorted({
    ...board,
    parts: [...board.parts, structuredClone(part)],
    connections: [...board.connections, ...structuredClone(links)],
  });
}

/** Keep, remove or draw a link: an optional given link or a candidate. */
export function setLinkPresent(
  board: BoardSnapshot,
  baseline: BoardSnapshot,
  policy: PathBuildPolicy,
  id: string,
  present: boolean,
): BoardSnapshot {
  const candidate = policy.candidateConnections?.find((row) => row.connection.id === id);
  const link = candidate?.connection ?? baseline.connections.find((row) => row.id === id);
  if (!link) return board;
  const matches = (row: Link) => row.id === id || (candidate !== undefined && sameEnds(row, link));
  const has = board.connections.some(matches);
  if (present === has) return board;
  if (!present) return { ...board, connections: board.connections.filter((row) => !matches(row)) };
  const parts = new Set(board.parts.map((part) => part.id));
  if (!parts.has(link.from.node) || !parts.has(link.to.node)) return board;
  return sorted({ ...board, connections: [...board.connections, structuredClone(link)] });
}

/** Set a knob value on its part or zone. The value keeps the type of the given value. */
export function setKnob(board: BoardSnapshot, knob: PathKnob, value: string): BoardSnapshot {
  if (!Object.hasOwn(knob.values, value)) return board;
  const update = <T extends Part | Zone>(row: T): T =>
    row.id === knob.owner
      ? { ...row, props: { ...row.props, [knob.prop]: typedValue(value, row.props[knob.prop]) } }
      : row;
  return { ...board, parts: board.parts.map(update), zones: board.zones.map(update) };
}

/** The monthly price of a part with a setting, when the policy names one. */
export function settingPrice(
  policy: PathBuildPolicy | undefined,
  type: string,
  props: Record<string, PropertyValue>,
): number | undefined {
  return policy?.prices?.find(
    (row) => row.partType === type && valueKey(props[row.prop ?? "configuration"]) === row.value,
  )?.usdPerMonth;
}

/** The monthly price of a part: the setting price, else the catalog price item. */
export function partPrice(
  policy: PathBuildPolicy | undefined,
  part: Pick<Part, "type" | "props">,
  catalog: readonly PartSpec[],
  prices: PriceTable,
): number | undefined {
  const setting = settingPrice(policy, part.type, part.props);
  if (setting !== undefined) return setting;
  const item = catalog.find((spec) => spec.id === part.type)?.priceItem;
  const price = item ? prices.items[item] : undefined;
  return price?.unit === "month" ? price.usd : undefined;
}

export type RouteState = "used" | "backup" | "missing";
/**
 * The route order of each slot that has choices, as the engine binds it: the routes that
 * a knob prefers first, then the policy order. The first route whose parts and links are
 * all on the board carries the slot. The other present routes are backups.
 */
export function routeStatus(
  source: PathSpec,
  policy: PathBuildPolicy,
  board: BoardSnapshot,
): { slot: string; routes: { id: string; state: RouteState }[] }[] {
  const parts = new Set(board.parts.map((part) => part.id));
  const candidates = policy.candidateConnections ?? [];
  const kept = (id: string) =>
    board.connections.some((link) => link.id === id) ||
    candidates.some(
      ({ connection }) =>
        connection.id === id &&
        board.connections.some((link) => link.id === id || sameEnds(link, connection)),
    );
  const nodeKept = (id: string) => {
    const node = source.nodes.find((row) => row.id === id);
    return !node?.boardPartId || parts.has(node.boardPartId);
  };
  const segmentKept = (id: string) => {
    const segment = source.segments.find((row) => row.id === id);
    if (!segment || !nodeKept(segment.from) || !nodeKept(segment.to)) return false;
    return (
      segment.kind === "delay" || !segment.boardConnectionId || kept(segment.boardConnectionId)
    );
  };
  const routeKept = (id: string) =>
    source.routes.find((route) => route.id === id)?.segments.every(segmentKept) ?? false;
  const preferred: RouteBinding[] = [];
  for (const knob of policy.knobs ?? []) {
    const value = valueKey(ownerOf(board, knob.owner)?.props[knob.prop]);
    const setting = value === undefined ? undefined : knob.values[value];
    preferred.push(...(setting?.routes ?? []));
  }
  const bindings = source.pathSets[0]?.bindings ?? [];
  const slots = new Set([
    ...(policy.routes ?? []).map((row) => row.slot),
    ...preferred.map((row) => row.slot),
  ]);
  return bindings
    .filter((binding) => slots.has(binding.slot))
    .map((binding) => {
      const order = [
        ...preferred.filter((row) => row.slot === binding.slot).map((row) => row.routeId),
        ...(policy.routes?.find((row) => row.slot === binding.slot)?.routeIds ?? [binding.routeId]),
      ].filter((id, index, all) => all.indexOf(id) === index);
      let used = false;
      return {
        slot: binding.slot,
        routes: order.map((id) => {
          if (!routeKept(id)) return { id, state: "missing" as const };
          const state = used ? ("backup" as const) : ("used" as const);
          used = true;
          return { id, state };
        }),
      };
    });
}

function canonical(value: unknown): string {
  if (Array.isArray(value)) return `[${value.map(canonical).join(",")}]`;
  if (value !== null && typeof value === "object")
    return `{${Object.entries(value)
      .filter(([, item]) => item !== undefined)
      .sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
      .map(([key, item]) => `${JSON.stringify(key)}:${canonical(item)}`)
      .join(",")}}`;
  return JSON.stringify(value);
}

/**
 * Edits from the given board, as a Fix level counts them: each changed part property,
 * type or parent, each added or removed part, each changed, added or removed link, and
 * each changed zone. Positions do not count.
 */
export function editCount(given: BoardSnapshot, board: BoardSnapshot): number {
  let edits = 0;
  for (const old of given.parts) {
    const part = board.parts.find((row) => row.id === old.id);
    if (!part) {
      edits++;
      continue;
    }
    if (part.type !== old.type) edits++;
    if (part.parent !== old.parent) edits++;
    for (const key of new Set([...Object.keys(old.props), ...Object.keys(part.props)]))
      if (canonical(part.props[key]) !== canonical(old.props[key])) edits++;
  }
  edits += board.parts.filter((part) => !given.parts.some((old) => old.id === part.id)).length;
  for (const old of given.connections) {
    const link = board.connections.find((row) => row.id === old.id);
    if (!link || canonical(link) !== canonical(old)) edits++;
  }
  edits += board.connections.filter(
    (link) => !given.connections.some((old) => old.id === link.id),
  ).length;
  for (const old of given.zones)
    if (
      !board.zones.some(
        (zone) =>
          zone.id === old.id &&
          zone.parent === old.parent &&
          zone.type === old.type &&
          canonical(zone.props) === canonical(old.props),
      )
    )
      edits++;
  edits += board.zones.filter((zone) => !given.zones.some((old) => old.id === zone.id)).length;
  return edits;
}

type PropMap = { get(key: string): unknown; set(key: string, value: unknown): void };
export interface DocTarget {
  doc: BoardModel["doc"];
  readOnly: { peek(): boolean };
  editingEnabled: { peek(): boolean };
  undoManager: { stopCapturing(): void };
}

/**
 * Change the board document to `next` in one undo step. Parts, zones and links that
 * stay keep their position, label and route. New ones come from `next` with the order
 * of the given board, so a part that comes back looks the same as before.
 */
export function applyBoard(model: DocTarget, next: BoardSnapshot, given: BoardSnapshot): void {
  if (model.readOnly.peek()) throw new Error("Update available. Reload.");
  if (!model.editingEnabled.peek())
    throw new Error("Pause the simulation before changing the board.");
  const { nodes, links } = roots(model.doc);
  const order = [...given.zones, ...given.parts].map((row) => row.id);
  const wanted = new Map<string, Part | Zone>(
    [...next.zones, ...next.parts].map((row) => [row.id, row]),
  );
  const wantedLinks = new Map(next.connections.map((link) => [link.id, link]));
  model.undoManager.stopCapturing();
  model.doc.transact(() => {
    for (const [id, node] of [...nodes.entries()]) {
      const kind = node.get("kind");
      if (kind !== "part" && kind !== "zone") continue;
      const row = wanted.get(id);
      if (!row) {
        nodes.delete(id);
        continue;
      }
      const props = node.get("props") as PropMap | undefined;
      for (const [key, value] of Object.entries(row.props))
        if (props && canonical(props.get(key)) !== canonical(value)) props.set(key, value);
    }
    for (const [id, row] of wanted) {
      if (nodes.has(id)) continue;
      const { id: _id, ...fields } = row;
      const at = order.indexOf(id);
      nodes.set(
        id,
        nodeRecord({
          ...fields,
          kind: "w" in row ? "zone" : "part",
          z: String(at < 0 ? nodes.size : at).padStart(8, "0"),
          label: "",
          v: 1,
        }),
      );
    }
    for (const [id, link] of [...links.entries()]) {
      const from = (link.get("from") as Link["from"] | undefined)?.node;
      const to = (link.get("to") as Link["to"] | undefined)?.node;
      if (!wantedLinks.has(id) || (from && !wanted.has(from)) || (to && !wanted.has(to)))
        links.delete(id);
    }
    for (const [id, link] of wantedLinks) {
      if (links.has(id)) continue;
      const { id: _id, ...fields } = link;
      links.set(id, linkRecord(fields));
    }
  }, LOCAL);
}

/** The name of a part type; the board knows the Path lab types. */
export function pathPartName(type: string): string {
  return partName(type);
}

/**
 * The second line on the package of a Path part: its role or its setting, with the name
 * from the level text ("Replica", "8 MiB per core"). Empty when it has neither.
 */
export function pathPartDetail(
  props: Readonly<Record<string, unknown>>,
  names?: Readonly<Record<string, string>> | null,
): string {
  const value = props.role ?? props.configuration;
  return typeof value === "string" && value ? pathName(value, names) : "";
}

export interface PartSetting {
  part: Part;
  key: string;
  value: string | undefined;
  /** The values that the player can pick. Empty when the level shows the value only. */
  values: string[];
}
/**
 * Part settings that the level text names in `options`, for example the role of each city
 * (light-10: replica or users). Knob settings and settings with no name are not included:
 * the knob list and the Path controls show them. The catalog says which can change.
 */
export function partSettings(
  board: BoardSnapshot,
  catalog: readonly PartSpec[],
  policy: PathBuildPolicy,
  names: Readonly<Record<string, string>> | null | undefined,
): PartSetting[] {
  if (!names) return [];
  const knobs = new Set((policy.knobs ?? []).map((knob) => `${knob.owner}\u0000${knob.prop}`));
  return board.parts.flatMap((part) =>
    Object.entries(catalog.find((spec) => spec.id === part.type)?.props ?? {})
      .filter(([key]) => Object.hasOwn(names, key) && !knobs.has(`${part.id}\u0000${key}`))
      .map(([key, spec]) => ({
        part,
        key,
        value: valueKey(part.props[key] ?? spec.default),
        values: spec.editable && spec.type === "string" ? [...spec.values] : [],
      })),
  );
}

/** Set one part setting on the board. Values outside the list do not change the board. */
export function setPartSetting(
  board: BoardSnapshot,
  setting: PartSetting,
  value: string,
): BoardSnapshot {
  if (!setting.values.includes(value)) return board;
  return {
    ...board,
    parts: board.parts.map((part) =>
      part.id === setting.part.id
        ? { ...part, props: { ...part.props, [setting.key]: value } }
        : part,
    ),
  };
}

/**
 * A name for a Path id (a profile, route, slot or knob value): the name in the level text
 * (`options`), else plain words ("hw.nic.25g" is "NIC 25G").
 */
export function pathName(id: string, names?: Readonly<Record<string, string>> | null): string {
  const named = names && Object.hasOwn(names, id) ? names[id] : undefined;
  return named || pathValueName(id);
}
