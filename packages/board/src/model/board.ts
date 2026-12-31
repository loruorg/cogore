import type { BoardSnapshot, PropertySpec, Protocol } from "@cogore/schema";
import { signal } from "@preact/signals-core";
import * as Y from "yjs";
import {
  createId,
  documentSnapshot,
  importDocument,
  LOCAL,
  linkRecord,
  nodeRecord,
  REPAIR,
  roots,
  simulationSnapshot,
} from "../doc/document";
import { repairDocument } from "../doc/integrity";
import {
  type BoardLinkSnapshot,
  type BoardNodeSnapshot,
  type IntegrityIssue,
  MAX_BOARD_LINKS,
  MAX_BOARD_NODES,
  type Point,
  type ZoneKind,
} from "../doc/schema";
import { type Catalog, compatiblePorts, propertyDefaults, validateProperty } from "./catalog";
import {
  queueAnchorIds,
  queueBoardViolations,
  queuePortChoices,
  queueProperty,
  queueSourceV2,
  queueValueValid,
  scopedPartAllowed,
} from "./queue-policy";
import { SceneIndex } from "./scene";
import {
  catalogDefaults,
  FIXED_TUNE_SETTING,
  linkField,
  ownEntry,
  replicaTimingViolations,
  TUNE_LINK_FIELDS,
  type TuneLevel,
  tuneControlViolations,
  tuneTopologyValid,
} from "./tune-controls";

export type Camera = { x: number; y: number; zoom: number };
export type Tool = "select" | "hand" | "connect" | "zone" | "note" | "cut";
/** The left or right pad column of a package. */
export type PadSide = "left" | "right";
/** What a mouse or pen points at. Touch has no hover. */
export type BoardHover =
  | { kind: "part"; id: string }
  | { kind: "port"; id: string; side: PadSide }
  | { kind: "trace"; id: string };
/** A link that the player draws from a part. Session state only, never in the document. */
export interface LinkDrag {
  /** The part where the drag started. */
  source: string;
  side: PadSide;
  /** Pointer position in world units. */
  point: Point;
  /** The part under the pointer, or null. */
  target: string | null;
  /** Each part that can take this link, with the link direction to use. */
  targets: ReadonlyMap<string, { from: string; to: string }>;
  /** Set once on release: connected, cancelled on empty board, or refused by the target. */
  end?: "connect" | "cancel" | "reject";
}

export function defaultLink(
  from: string,
  to: string,
  fromPort: string,
  toPort: string,
  protocol: Protocol,
): BoardLinkSnapshot {
  return {
    from: { node: from, port: fromPort },
    to: { node: to, port: toPort },
    protocol,
    bandwidth: "auto",
    latency: "auto",
    tls: true,
    loss: 0,
    timeoutMs: 10_000,
    retries: 0,
    backoff: { kind: "exponential", baseMs: 100, maxMs: 30_000 },
    jitter: 0.2,
    pool: { maxConnections: 6, idleTimeoutMs: 30_000, keepAlive: true },
    dir: "both",
    cut: false,
  };
}

/** What the player did, for sound and vibration. */
export type BoardAction = "lift" | "pick" | "land" | "connect" | "cut" | "off" | "undo";

export class BoardModel {
  readonly scene: SceneIndex;
  readonly selection = signal<ReadonlySet<string>>(new Set());
  readonly camera = signal<Camera>({ x: 0, y: 0, zoom: 1 });
  readonly tool = signal<Tool>("select");
  /** The part, pad column or trace under a mouse or pen. */
  readonly hover = signal<BoardHover | null>(null);
  /** The link the player draws now, or null. The last value before null carries `end`. */
  readonly linking = signal<LinkDrag | null>(null);
  /** True while pointer input offers drag to connect. A selected part then shows its handles. */
  readonly linkHandles = signal(false);
  readonly readOnly = signal(false);
  readonly editingEnabled = signal(true);
  readonly issues = signal<IntegrityIssue[]>([]);
  readonly announcement = signal("");
  readonly historyRevision = signal(0);
  readonly undoManager: Y.UndoManager;
  readonly tuneErrors = signal<readonly string[]>([]);
  private readonly levelPolicy: TuneLevel | undefined;
  private readonly data;
  private repairing = false;
  private commandName = "";
  private readonly repairListener: (transaction: Y.Transaction) => void;

  constructor(
    readonly doc: Y.Doc,
    readonly catalog: Catalog,
    level?: TuneLevel,
    private readonly onAction?: (action: BoardAction) => void,
  ) {
    this.levelPolicy = level ? structuredClone(level) : undefined;
    this.data = roots(doc);
    const repair = repairDocument(doc, catalog);
    this.readOnly.value = repair.readOnly;
    this.issues.value = repair.issues;
    this.scene = new SceneIndex(doc);
    this.undoManager = new Y.UndoManager([this.data.nodes, this.data.links, this.data.meta], {
      trackedOrigins: new Set([LOCAL]),
      captureTimeout: 0,
    });
    this.undoManager.on("stack-item-added", ({ stackItem }) => {
      stackItem.meta.set("selection", [...this.selection.peek()]);
      stackItem.meta.set("camera", { ...this.camera.peek() });
      stackItem.meta.set("name", this.commandName);
      // "Undid: ..." is about the last undo. A new edit makes it old.
      this.announcement.value = "";
      this.historyRevision.value++;
    });
    this.undoManager.on("stack-item-popped", ({ stackItem, type }) => {
      const selected = stackItem.meta.get("selection") as string[] | undefined;
      if (selected)
        this.select(selected.filter((id) => this.scene.nodes.has(id) || this.scene.links.has(id)));
      const camera = stackItem.meta.get("camera") as Camera | undefined;
      if (camera) this.camera.value = camera;
      this.announcement.value = `${type === "undo" ? "Undid" : "Redid"}: ${stackItem.meta.get("name") ?? "board change"}`;
      this.historyRevision.value++;
    });
    this.repairListener = (transaction) => {
      if (this.repairing || transaction.origin === REPAIR || transaction.changed.size === 0) return;
      this.repairing = true;
      try {
        const result = repairDocument(doc, catalog);
        this.readOnly.value = result.readOnly;
        if (result.issues.length) this.issues.value = result.issues;
        this.refreshTuneErrors();
      } finally {
        this.repairing = false;
      }
    };
    doc.on("afterTransaction", this.repairListener);
    this.refreshTuneErrors();
  }

  private tuneViolations(board: BoardSnapshot): string[] {
    const level = this.levelPolicy;
    if (!level) return queueBoardViolations({ type: "build", given: board }, board, this.catalog);
    const defaults = catalogDefaults(this.catalog);
    const errors =
      level.type === "tune" && level.tuneControls
        ? tuneControlViolations(level.tuneControls, level.given, board, defaults)
        : [];
    errors.push(...replicaTimingViolations(level, board, defaults));
    errors.push(...queueBoardViolations(level, board, this.catalog));
    if (level.type === "tune" && !tuneTopologyValid(level.given, board)) errors.push("topology");
    return errors;
  }

  private refreshTuneErrors(): void {
    this.tuneErrors.value = this.tuneViolations(simulationSnapshot(this.doc));
  }

  replicaDelays(id: string): readonly number[] | undefined {
    return ownEntry(this.levelPolicy?.replicationTiming, id)?.applyDelaySeconds.slice();
  }

  private fixedReplicaSetting(id: string, key: string): boolean {
    return (
      (key === "replicas" || key === "replicaLagS") &&
      ownEntry(this.levelPolicy?.replicationTiming, id) !== undefined
    );
  }

  /**
   * Requests per second that a client part sends, from the level traffic classes. Undefined
   * when the level has no class from this part.
   */
  sendRate(id: string): number | undefined {
    let total: number | undefined;
    for (const item of this.levelPolicy?.traffic?.classes ?? [])
      if (item.from === id && Number.isFinite(item.rate.base))
        total = (total ?? 0) + Math.max(0, item.rate.base);
    return total;
  }

  get queueV2(): boolean {
    return queueSourceV2(this.levelPolicy) !== undefined;
  }

  isLocked(id: string): boolean {
    const source = queueSourceV2(this.levelPolicy);
    return Boolean(
      this.scene.nodes.get(id)?.locked || (source && queueAnchorIds(source).includes(id)),
    );
  }

  canAddPart(type: string): boolean {
    return this.catalog.has(type) && scopedPartAllowed(type, this.levelPolicy);
  }

  propertySpec(id: string, key: string): PropertySpec | undefined {
    const node = this.scene.nodes.get(id);
    if (!node) return undefined;
    const spec = this.catalog.get(
      node.type === "zone.host" ? String(node.props.priceItem ?? "host.vps.2-8") : node.type,
    );
    const source = queueSourceV2(this.levelPolicy);
    return source ? queueProperty(source, node.type, key, spec) : spec?.props[key];
  }

  connectionChoices(from: string, to: string) {
    const choices = compatiblePorts(from, to, this.scene.nodes, this.scene.links, this.catalog);
    return this.queueV2
      ? queuePortChoices(choices, from, to, this.scene.nodes, this.scene.links)
      : choices;
  }

  /** Tune levels keep their parts and links. Only settings change. */
  get fixedTopology(): boolean {
    return this.levelPolicy?.type === "tune";
  }

  /** True when the player may add or remove links now. */
  get canEditLinks(): boolean {
    return !this.readOnly.peek() && this.editingEnabled.peek() && !this.fixedTopology;
  }

  /** True when a new link from `from` to `to` is allowed now. */
  canConnect(from: string, to: string): boolean {
    if (from === to || !this.canEditLinks) return false;
    const source = queueSourceV2(this.levelPolicy);
    if (source && this.scene.links.size >= source.policy.maxLinks) return false;
    if (this.data.links.size >= MAX_BOARD_LINKS) return false;
    return this.connectionChoices(from, to).length > 0;
  }

  canSetProperty(id: string, key: string): boolean {
    const node = this.scene.nodes.get(id);
    if (!node) return false;
    const spec = this.catalog.get(
      node.type === "zone.host" ? String(node.props.priceItem ?? "host.vps.2-8") : node.type,
    );
    if (!spec?.props[key]?.editable) return false;
    const level = this.levelPolicy;
    if (this.fixedReplicaSetting(id, key)) return false;
    const source = queueSourceV2(level);
    if (source) {
      if (!queueProperty(source, node.type, key, spec)) return false;
      return !this.isLocked(id) || (id === source.bindings.queueId && node.type === "queue.inbox");
    }
    if (level?.type === "tune") {
      if (level.tuneControls)
        return (
          node.kind === "part" && (ownEntry(level.tuneControls.parts, id)?.includes(key) ?? false)
        );
      return node.kind === "part" || !node.locked;
    }
    return !node.locked;
  }

  canSetConnectionField(id: string, field: string): boolean {
    if (!this.scene.links.has(id)) return false;
    const level = this.levelPolicy;
    if (this.queueV2) return field === "cut";
    if (level?.type !== "tune") return true;
    if (!TUNE_LINK_FIELDS.some((candidate) => candidate === field)) return false;
    return (
      level.tuneControls == null ||
      (ownEntry(level.tuneControls.connections, id)?.some((candidate) => candidate === field) ??
        false)
    );
  }

  private command(name: string, apply: () => void): void {
    if (this.readOnly.peek()) throw new Error("Update available. Reload.");
    if (!this.editingEnabled.peek())
      throw new Error("Pause the simulation before changing the board.");
    this.undoManager.stopCapturing();
    this.commandName = name;
    this.doc.transact(apply, LOCAL);
  }

  select(ids: Iterable<string>): void {
    this.selection.value = new Set(ids);
  }

  importFile(value: unknown): void {
    const parsed = importDocument(value);
    const snapshot = documentSnapshot(parsed);
    const candidate = simulationSnapshot(parsed);
    // V2 must reject dangling routes before the general snapshot drops them.
    if (this.queueV2)
      candidate.connections = Object.entries(snapshot.links).map(([id, link]) => ({ ...link, id }));
    const violations = this.tuneViolations(candidate);
    parsed.destroy();
    if (violations.length)
      throw new Error(`${FIXED_TUNE_SETTING} Check: ${violations.join(", ")}.`);
    this.command("imported board", () => {
      this.data.meta.clear();
      this.data.nodes.clear();
      this.data.links.clear();
      for (const [key, item] of Object.entries(snapshot.meta)) this.data.meta.set(key, item);
      for (const [id, node] of Object.entries(snapshot.nodes))
        this.data.nodes.set(id, nodeRecord(node));
      for (const [id, link] of Object.entries(snapshot.links))
        this.data.links.set(id, linkRecord(link));
    });
    this.select([]);
  }

  addPart(type: string, point: Point, parent: string | null = null): string {
    const spec = this.catalog.get(type);
    if (!spec) throw new Error("Unknown part type.");
    if (!this.canAddPart(type)) throw new Error("This part is not available in this level.");
    const source = queueSourceV2(this.levelPolicy);
    if (source && this.scene.nodes.size >= source.policy.maxParts)
      throw new RangeError("Board size limit exceeded.");
    if (this.data.nodes.size >= MAX_BOARD_NODES) throw new RangeError("Board size limit exceeded.");
    const id = createId();
    this.command("added part", () =>
      this.data.nodes.set(
        id,
        nodeRecord({
          kind: spec.behaviour === "zone" ? "zone" : "part",
          type: spec.behaviour === "zone" ? "zone.host" : type,
          ...point,
          ...(spec.behaviour === "zone" ? { w: 320, h: 240 } : {}),
          parent,
          z: String(this.data.nodes.size).padStart(8, "0"),
          label: "",
          props: {
            ...propertyDefaults(spec),
            ...(spec.behaviour === "zone" ? { priceItem: spec.priceItem } : {}),
          },
          locked: false,
          v: 1,
        }),
      ),
    );
    this.select([id]);
    this.onAction?.("land");
    return id;
  }

  addNote(point: Point, text = ""): string {
    if (this.data.nodes.size >= MAX_BOARD_NODES) throw new RangeError("Board size limit exceeded.");
    const id = createId();
    this.command("added note", () =>
      this.data.nodes.set(
        id,
        nodeRecord({
          kind: "note",
          type: "note",
          ...point,
          w: 192,
          h: 96,
          parent: null,
          z: String(this.data.nodes.size).padStart(8, "0"),
          label: text.slice(0, 4096),
          props: {},
          locked: false,
          v: 1,
        }),
      ),
    );
    this.select([id]);
    return id;
  }

  /** Only a drop inside a host can change the assignment. Free layout edits keep it. */
  hostAt(center: Point): string | null {
    for (const host of this.scene.nodes.values()) {
      if (
        host.type === "zone.host" &&
        center.x >= host.x &&
        center.x < host.x + host.w &&
        center.y >= host.y &&
        center.y < host.y + host.h
      )
        return host.id;
    }
    return null;
  }

  /** A tap and a drop must move both the part and its resource usage in one undo. */
  moveToHost(id: string, hostId: string): void {
    const part = this.scene.nodes.get(id),
      host = this.scene.nodes.get(hostId);
    if (
      part?.kind !== "part" ||
      this.catalog.get(part.type)?.family === "clients" ||
      this.isLocked(id) ||
      this.fixedTopology ||
      host?.type !== "zone.host" ||
      part.parent === hostId
    )
      return;
    const siblings = [...this.scene.nodes.values()].filter((node) => node.parent === hostId);
    let x = host.x + (host.w - part.w) / 2,
      y = host.y + (host.h - part.h) / 2 + 12;
    const free = (a: number, b: number) =>
      siblings.every(
        (node) =>
          node.x + node.w <= a ||
          a + part.w <= node.x ||
          node.y + node.h <= b ||
          b + part.h <= node.y,
      );
    if (!free(x, y)) {
      search: for (let b = host.y + 32; b + part.h <= host.y + host.h; b += 16)
        for (let a = host.x + 8; a + part.w <= host.x + host.w; a += 16)
          if (free(a, b)) {
            x = a;
            y = b;
            break search;
          }
    }
    this.drop([id], x - part.x, y - part.y, false);
  }

  move(ids: Iterable<string>, dx: number, dy: number, snap = true): void {
    this.position(ids, dx, dy, { snap, drop: false });
  }

  drop(ids: Iterable<string>, dx: number, dy: number, snap = true): void {
    this.position(ids, dx, dy, { snap, drop: true });
  }

  private position(
    ids: Iterable<string>,
    dx: number,
    dy: number,
    { snap, drop }: { snap: boolean; drop: boolean },
  ): void {
    if (!Number.isFinite(dx) || !Number.isFinite(dy)) throw new TypeError("Invalid position.");
    const moved = new Set(ids);
    for (const id of [...moved])
      if (this.scene.nodes.get(id)?.kind === "zone")
        for (const child of this.scene.descendants(id)) moved.add(child);
    let landed = false;
    this.command(`moved ${moved.size} parts`, () => {
      for (const id of moved) {
        const record = this.data.nodes.get(id),
          node = this.scene.nodes.get(id);
        if (!record || !node || this.isLocked(id)) continue;
        const x = snap ? Math.round((node.x + dx) / 8) * 8 : node.x + dx;
        const y = snap ? Math.round((node.y + dy) / 8) * 8 : node.y + dy;
        record.set("x", x);
        record.set("y", y);
        if (drop && node.kind === "part" && !this.fixedTopology && !moved.has(node.parent ?? "")) {
          const host = this.hostAt({ x: x + node.w / 2, y: y + node.h / 2 });
          if (host && host !== node.parent && this.catalog.get(node.type)?.family !== "clients")
            record.set("parent", host);
          landed = true;
        }
      }
    });
    if (landed) this.onAction?.("land");
  }

  rename(id: string, text: string): void {
    const record = this.data.nodes.get(id) ?? this.data.links.get(id);
    if (!record || this.isLocked(id)) return;
    this.command("renamed part", () => {
      let label = record.get("label");
      if (!(label instanceof Y.Text)) {
        label = new Y.Text();
        record.set("label", label);
      }
      const value = label as Y.Text;
      value.delete(0, value.length);
      value.insert(0, text.slice(0, record.get("kind") === "note" ? 4096 : 120));
    });
  }

  setProperty(ids: Iterable<string>, key: string, value: unknown): void {
    const records = [...ids].flatMap((id) => {
      const node = this.scene.nodes.get(id),
        record = this.data.nodes.get(id);
      if (!node || !record) return [];
      if (!this.canSetProperty(id, key)) {
        if (this.queueV2 || this.levelPolicy?.type === "tune" || this.fixedReplicaSetting(id, key))
          throw new Error(FIXED_TUNE_SETTING);
        if (node.locked) return [];
      }
      const spec = this.catalog.get(
        node.type === "zone.host" ? String(node.props.priceItem ?? "host.vps.2-8") : node.type,
      );
      if (
        !spec ||
        !validateProperty(spec, key, value) ||
        (this.queueV2 && !queueValueValid(this.propertySpec(id, key), value))
      )
        throw new TypeError("Invalid part setting.");
      return [record];
    });
    this.command("changed setting", () => {
      for (const record of records) (record.get("props") as Y.Map<unknown>).set(key, value);
    });
  }

  setParent(id: string, parent: string | null): void {
    const node = this.scene.nodes.get(id);
    if (!node || this.isLocked(id)) return;
    if (
      parent &&
      (this.scene.nodes.get(parent)?.kind !== "zone" ||
        parent === id ||
        this.scene.descendants(id).includes(parent))
    )
      throw new Error("Select a valid host or zone.");
    this.command("changed host", () => this.data.nodes.get(id)?.set("parent", parent));
  }

  /** Changes link settings. `mtls: false` and `grant: undefined` remove those fields. */
  setConnection(
    id: string,
    patch: Omit<Partial<BoardLinkSnapshot>, "grant"> & {
      grant?: BoardLinkSnapshot["grant"] | undefined;
    },
  ): void {
    const link = this.scene.links.get(id);
    if (!link) return;
    const allowed = new Set([
      "protocol",
      "bandwidth",
      "latency",
      "tls",
      "loss",
      "timeoutMs",
      "retries",
      "backoff",
      "jitter",
      "pool",
      "dir",
      "cut",
      "mtls",
      "grant",
    ]);
    if (Object.keys(patch).some((key) => !allowed.has(key)))
      throw new Error("Invalid trace setting.");
    const next = { ...link, ...patch };
    if (this.queueV2 && link.cut && !next.cut) {
      const other = new Map(this.scene.links);
      other.delete(id);
      const choices = compatiblePorts(
        link.from.node,
        link.to.node,
        this.scene.nodes,
        other,
        this.catalog,
      );
      if (
        !queuePortChoices(choices, link.from.node, link.to.node, this.scene.nodes, other).some(
          (choice) => choice.from === link.from.port && choice.to === link.to.port,
        )
      )
        throw new Error("This output already has an active route.");
    }
    for (const key of Object.keys(patch)) {
      const fields =
        key === "pool"
          ? ["pool.maxConnections", "pool.idleTimeoutMs", "pool.keepAlive"]
          : key === "backoff"
            ? ["backoff.kind", "backoff.baseMs", "backoff.maxMs"]
            : [key];
      if (
        fields.some(
          (field) =>
            !this.canSetConnectionField(id, field) &&
            JSON.stringify(linkField(link, field)) !== JSON.stringify(linkField(next, field)),
        )
      ) {
        throw new Error(FIXED_TUNE_SETTING);
      }
    }
    const links = new Map(this.scene.links);
    links.delete(id);
    if (
      !compatiblePorts(link.from.node, link.to.node, this.scene.nodes, links, this.catalog).some(
        (choice) =>
          choice.protocol === next.protocol &&
          choice.from === link.from.port &&
          choice.to === link.to.port,
      )
    )
      throw new Error("This protocol does not match the ports.");
    const positive = (n: unknown) => typeof n === "number" && Number.isFinite(n) && n >= 0;
    if (
      ![next.loss, next.jitter].every((n) => positive(n) && n <= 1) ||
      ![
        next.timeoutMs,
        next.retries,
        next.backoff.baseMs,
        next.backoff.maxMs,
        next.pool.maxConnections,
        next.pool.idleTimeoutMs,
      ].every(positive) ||
      !Number.isInteger(next.retries) ||
      !Number.isInteger(next.pool.maxConnections) ||
      next.pool.maxConnections < 1 ||
      ![next.bandwidth, next.latency].every((n) => n === "auto" || positive(n)) ||
      ![next.tls, next.cut, next.pool.keepAlive].every((n) => typeof n === "boolean") ||
      ![undefined, true, false].includes(next.mtls) ||
      ![undefined, null, "read", "write", "admin"].includes(next.grant) ||
      !["none", "fixed", "linear", "exponential"].includes(next.backoff.kind) ||
      !["one", "both"].includes(next.dir)
    ) {
      throw new Error("Trace values are outside the allowed range.");
    }
    this.command("changed trace", () => {
      const stored = this.data.links.get(id);
      for (const [key, value] of Object.entries(patch)) {
        // An optional link fact at its default leaves the stored link.
        if ((key === "mtls" || key === "grant") && !value) stored?.delete(key);
        else stored?.set(key, value);
      }
    });
    if (next.cut !== link.cut) this.onAction?.(next.cut ? "cut" : "connect");
  }

  connect(
    from: string,
    to: string,
    protocol?: Protocol,
    ports?: { from: string; to: string },
  ): string {
    const source = queueSourceV2(this.levelPolicy);
    if (source && this.scene.links.size >= source.policy.maxLinks)
      throw new RangeError("Board size limit exceeded.");
    if (this.data.links.size >= MAX_BOARD_LINKS) throw new RangeError("Board size limit exceeded.");
    const choices = this.connectionChoices(from, to);
    if (this.queueV2 && !ports) throw new Error("Select the source and target ports.");
    const choice = choices.find(
      (item) =>
        (!protocol || item.protocol === protocol) &&
        (!ports || (item.from === ports.from && item.to === ports.to)),
    );
    if (!choice) throw new Error("These parts have no compatible port.");
    const id = createId();
    this.command("connected parts", () =>
      this.data.links.set(
        id,
        linkRecord(defaultLink(from, to, choice.from, choice.to, choice.protocol)),
      ),
    );
    this.onAction?.("connect");
    return id;
  }

  private splicePlan(type: string, linkId: string, point: Point, id: string) {
    if (!this.canAddPart(type) || this.queueV2)
      throw new Error("Add the part, then select its ports.");
    const old = this.scene.links.get(linkId),
      spec = this.catalog.get(type);
    if (!old || !spec || spec.behaviour === "zone") throw new Error("Select a trace and a part.");
    if (this.data.nodes.size >= MAX_BOARD_NODES || this.data.links.size >= MAX_BOARD_LINKS)
      throw new RangeError("Board size limit exceeded.");
    const source = this.scene.nodes.get(old.from.node),
      target = this.scene.nodes.get(old.to.node);
    const added: BoardNodeSnapshot = {
      kind: "part",
      type,
      ...point,
      parent: source?.parent === target?.parent ? (source?.parent ?? null) : null,
      z: String(this.data.nodes.size).padStart(8, "0"),
      label: "",
      props: propertyDefaults(spec),
      locked: false,
      v: 1,
    };
    const nodes = new Map(this.scene.nodes);
    nodes.set(id, { ...added, id, w: 144, h: 88 });
    const links = new Map(this.scene.links);
    links.delete(linkId);
    const incoming = compatiblePorts(old.from.node, id, nodes, links, this.catalog)[0];
    const outgoing =
      compatiblePorts(id, old.to.node, nodes, links, this.catalog).find(
        (item) => item.protocol === old.protocol,
      ) ?? compatiblePorts(id, old.to.node, nodes, links, this.catalog)[0];
    if (!incoming || !outgoing) throw new Error("This part cannot join this trace.");
    return { old, added, incoming, outgoing };
  }

  canSplice(type: string, linkId: string): boolean {
    if (this.readOnly.peek() || !this.editingEnabled.peek()) return false;
    try {
      // This preview ID cannot collide with a valid stored board ID.
      this.splicePlan(type, linkId, { x: 0, y: 0 }, "~");
      return true;
    } catch {
      return false;
    }
  }

  splice(type: string, linkId: string, point: Point): string {
    const id = createId();
    const { old, added, incoming, outgoing } = this.splicePlan(type, linkId, point, id);
    this.command("inserted part", () => {
      this.data.nodes.set(id, nodeRecord(added));
      this.data.links.delete(linkId);
      this.data.links.set(
        createId(),
        linkRecord({ ...old, to: { node: id, port: incoming.to }, protocol: incoming.protocol }),
      );
      this.data.links.set(
        createId(),
        linkRecord({
          ...old,
          from: { node: id, port: outgoing.from },
          protocol: outgoing.protocol,
        }),
      );
    });
    this.select([id]);
    this.onAction?.("land");
    return id;
  }

  delete(ids: Iterable<string>): void {
    const deleted = new Set([...ids].filter((id) => !this.isLocked(id)));
    const disconnected = [...deleted].some((id) => this.scene.links.has(id));
    this.command("deleted selection", () => {
      for (const id of deleted) {
        const node = this.scene.nodes.get(id);
        for (const child of this.scene.children.get(id) ?? [])
          this.data.nodes.get(child)?.set("parent", node?.parent ?? null);
        this.data.nodes.delete(id);
        this.data.links.delete(id);
      }
      for (const [id, link] of this.scene.links)
        if (deleted.has(link.from.node) || deleted.has(link.to.node)) this.data.links.delete(id);
    });
    this.select([]);
    if (disconnected) this.onAction?.("cut");
    else if (deleted.size) this.onAction?.("off");
  }

  duplicate(ids: Iterable<string>, offset: Point = { x: 24, y: 24 }): string[] {
    const selected = new Set(ids);
    for (const id of [...selected])
      if (this.scene.nodes.get(id)?.kind === "zone")
        for (const child of this.scene.descendants(id)) selected.add(child);
    const mapping = new Map(
      [...selected]
        .filter((id) => this.scene.nodes.has(id) && !this.isLocked(id))
        .map((id) => [id, createId()]),
    );
    if (
      [...mapping.keys()].some((id) => {
        const node = this.scene.nodes.get(id);
        return !node || !this.canAddPart(node.type);
      })
    )
      throw new Error("This part is not available in this level.");
    const source = queueSourceV2(this.levelPolicy);
    if (source && this.scene.nodes.size + mapping.size > source.policy.maxParts)
      throw new RangeError("Board size limit exceeded.");
    const internalLinks = [...this.scene.links].filter(
      ([, link]) => mapping.has(link.from.node) && mapping.has(link.to.node),
    );
    if (
      this.data.nodes.size + mapping.size > MAX_BOARD_NODES ||
      this.data.links.size + internalLinks.length > MAX_BOARD_LINKS
    )
      throw new RangeError("Board size limit exceeded.");
    this.command("duplicated selection", () => {
      for (const [old, id] of mapping) {
        const node = this.data.nodes.get(old)?.toJSON() as BoardNodeSnapshot;
        this.data.nodes.set(
          id,
          nodeRecord({
            ...node,
            x: node.x + offset.x,
            y: node.y + offset.y,
            parent: mapping.get(node.parent ?? "") ?? node.parent,
            locked: false,
          }),
        );
      }
      for (const [, link] of internalLinks)
        this.data.links.set(
          createId(),
          linkRecord({
            ...link,
            from: { ...link.from, node: mapping.get(link.from.node) as string },
            to: { ...link.to, node: mapping.get(link.to.node) as string },
          }),
        );
    });
    const result = [...mapping.values()];
    this.select(result);
    return result;
  }

  wrap(ids: Iterable<string>, type: ZoneKind = "zone.host"): string | null {
    if (this.queueV2) throw new Error("This level does not use zones.");
    const selected = [...ids].filter((id) => !this.isLocked(id));
    const bounds = this.scene.bounds(selected);
    if (!bounds || this.data.nodes.size >= MAX_BOARD_NODES) return null;
    const id = createId();
    this.command("wrapped selection", () => {
      this.data.nodes.set(
        id,
        nodeRecord({
          kind: "zone",
          type,
          x: bounds.x - 32,
          y: bounds.y - 48,
          w: bounds.w + 64,
          h: bounds.h + 80,
          parent: null,
          z: "00000000",
          label: "",
          props: {},
          locked: false,
          v: 1,
        }),
      );
      for (const child of selected) this.data.nodes.get(child)?.set("parent", id);
    });
    this.select([id]);
    return id;
  }

  unwrap(ids: Iterable<string>): void {
    this.delete([...ids].filter((id) => this.scene.nodes.get(id)?.kind === "zone"));
  }

  cut(ids: Iterable<string>, cut = true): void {
    const selected = [...ids];
    if (selected.some((id) => this.scene.links.has(id) && !this.canSetConnectionField(id, "cut")))
      throw new Error(FIXED_TUNE_SETTING);
    if (this.queueV2 && !cut) {
      const next = new Map(this.scene.links);
      for (const id of selected) {
        const link = next.get(id);
        if (link) next.set(id, { ...link, cut });
      }
      const outputs = new Set<string>();
      for (const link of next.values()) {
        if (link.cut) continue;
        const key = `${link.from.node}:${link.from.port}`;
        if (outputs.has(key)) throw new Error("This output already has an active route.");
        outputs.add(key);
      }
    }
    const changed = selected.some((id) => this.scene.links.get(id)?.cut === !cut);
    this.command(cut ? "cut traces" : "healed traces", () => {
      for (const id of selected) this.data.links.get(id)?.set("cut", cut);
    });
    if (changed) this.onAction?.(cut ? "cut" : "connect");
  }

  /** Reports the start of a gesture: a part goes up from the board, or the player picks it. */
  gesture(action: "lift" | "pick"): void {
    this.onAction?.(action);
  }
  undo(): void {
    if (this.readOnly.peek() || !this.editingEnabled.peek()) return;
    if (this.undoManager.undo()) this.onAction?.("undo");
  }
  redo(): void {
    if (this.readOnly.peek() || !this.editingEnabled.peek()) return;
    if (this.undoManager.redo()) this.onAction?.("undo");
  }
  destroy(): void {
    this.doc.off("afterTransaction", this.repairListener);
    this.undoManager.destroy();
    this.scene.destroy();
  }
}
