import {
  attachPointers,
  type BoardDisplay,
  type BoardModel,
  beginTrayDrag,
  boardView,
  commands,
  exportDocument,
  frameBounds,
  isEditableTarget,
  keyCommand,
  type PlacementTarget,
  type Point,
  partName,
  placementTarget,
  placementTraces,
  placePart,
  screenToWorld,
  type TrafficSource,
  tracePoints,
  worldToScreen,
  zoomAt,
} from "@cogore/board";
import type { PartGauge, PriceTable, Span } from "@cogore/schema";
import {
  type ReactNode,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { createPortal } from "react-dom";
import defaultPrices from "../../../../../packages/content/prices/2026-10.json";
import { Icon } from "../../components/Icon";
import { boardRenderer as rendererChoice } from "../../lib/features";
import { useMessages } from "../../lib/i18n";
import { partInfo } from "../../lib/part-text";
import "./board.css";
import { BoardMenu } from "./BoardMenu";
import { CommandPalette, type PalettePart } from "./CommandPalette";
import {
  ConnectionFields,
  type ConnectionLabels,
  connectionLabelDefaults,
  type LinkLockPolicy,
} from "./ConnectionFields";
import {
  type CommandContext,
  type ConnectPick,
  commandExemptions,
  type PaletteMode,
  pageCommands,
  runBoardCommand,
} from "./commands";
import { KeyHelp } from "./KeyHelp";
import { isMac, keyOverrides, useKeyOverrides } from "./key-store";
import { PropertyField, type PropertyLabels } from "./PropertyField";
import { type BoardPortLabels, QueuePorts } from "./QueuePorts";

export const boardLabelDefaults = {
  controls: "Board controls",
  undo: "Undo",
  redo: "Redo",
  parts: "Parts",
  help: "Help",
  system: "System board",
  structure: "Board structure",
  nodeSummary: "{name}, {replicas}, {connections}",
  parent: ", in {parent}",
  cutSuffix: ", cut",
  keyHelp:
    "Use arrows to select parts. Press A to add, C to connect, I to inspect, and question mark for help. Tab leaves the board.",
  zoomOut: "Zoom out",
  zoom: "Zoom",
  zoomIn: "Zoom in",
  fit: "Fit",
  addPart: "Add part",
  addHeading: "Add a part",
  inspector: "Inspector",
  boardParts: "Board parts",
  keyboardHelp: "Keyboard help",
  closePanel: "Close panel",
  close: "Close",
  findPart: "Find a part",
  partsSummary: "{parts} · {connections}",
  traces: "Traces",
  traceNames: "{from} to {to}",
  name: "Name",
  partName: "Part name",
  copyDelays: "Fixed copy delays: {delays} s. The primary applies locally.",
  host: "Host or zone",
  noHost: "No host",
  connect: "Connect",
  duplicate: "Duplicate",
  deletePart: "Delete part",
  selectPart: "Select a part to inspect it.",
  importFile: "Import board file",
  partActions: "Part actions",
  placing: "Place {name}",
  place: "Place",
  cancel: "Cancel",
  inspect: "Inspect",
  import: "Import board file",
  export: "Export board file",
  fileMenu: "Board file",
  save: "Save",
  saveLocal: "Save on this device",
  status: "Board status",
  update: "Update available. Reload.",
  paused: "Editing is paused.",
  tuneChanged: "Fixed level settings changed: {fields}. Reset the board before running it.",
  selectTarget: "Select the target part.",
  placeHelp: "Tap the board or press Place.",
  savedLocal: "Saved on this device.",
  changeFailed: "The change could not be saved.",
  fixedParts: "This level has fixed parts. Change their settings.",
  fixedConnections: "This level has fixed connections. Change their settings.",
  connected: "Parts connected.",
  exported: "Board exported.",
  saved: "Board saved.",
  saveFailed: "The board could not be saved. Check device storage.",
  tooLarge: "Board file is too large.",
  imported: "Board imported.",
  readFailed: "Board file could not be read.",
};
export type BoardLabels = Readonly<typeof boardLabelDefaults> & {
  /** A number and its noun in the plural form of the locale: "1 connection", "2 connections". */
  count: (noun: "replicas" | "connections" | "parts", count: number) => string;
  partTitle: (type: string, id?: string) => string;
  /** The second line on a part package. Path levels show the role or the setting. */
  partDetail?: (type: string, id: string) => string;
  commandTitle: (id: string) => string;
  connection: ConnectionLabels;
};
export type BoardPropertyLabels = Readonly<
  Record<string, Readonly<Record<string, PropertyLabels>>>
>;
export const defaultBoardLabels: BoardLabels = {
  ...boardLabelDefaults,
  count: (noun, count) => `${count} ${count === 1 ? noun.slice(0, -1) : noun}`,
  partTitle: partName,
  commandTitle: (id) => id,
  connection: connectionLabelDefaults,
};
/** Key events that the board sent to the page for a rebound run key. */
const forwarded = new WeakSet<Event>();
/** The default key of each play page command. The page listens for these keys only. */
function pageKey(id: string, mac: boolean): KeyboardEventInit | null {
  switch (id) {
    case "toggleRun":
      return { key: "k", code: "KeyK" };
    case "slower":
      return { key: "j", code: "KeyJ" };
    case "faster":
      return { key: "l", code: "KeyL" };
    case "normalSpeed":
      return { key: "K", code: "KeyK", shiftKey: true };
    case "submit":
      return { key: "Enter", code: "Enter", metaKey: mac, ctrlKey: !mac };
  }
  return null;
}
/** Commands that the palette does not list: arrows, digits and context keys. */
const paletteHidden = (id: string) =>
  /^(select|extend|nudge|nudgeLarge)(Left|Right|Up|Down)$|^hotbar/.test(id) ||
  ["escape", "commands", "rename", "inspectFocus", "contextMenu", "palette"].includes(id);
const editCommands = new Set([
  "add",
  "palette",
  "connect",
  "delete",
  "duplicate",
  "wrap",
  "unwrap",
  "note",
  "undo",
  "redo",
]);

/** True while a modal dialog owns the keyboard. */
function modalOpen() {
  try {
    return Boolean(document.querySelector('dialog:modal, [aria-modal="true"]'));
  } catch {
    return Boolean(document.querySelector('dialog[open], [aria-modal="true"]'));
  }
}

/** Pixels on the right of the board that a page panel covers. The page sets this in CSS. */
export function occludedRight(element: Element) {
  return (
    Number.parseFloat(getComputedStyle(element).getPropertyValue("--board-occluded-right")) || 0
  );
}

/** Pixels at the bottom of the board that a page sheet covers. The page sets this in CSS. */
export function occludedBottom(element: Element) {
  return (
    Number.parseFloat(getComputedStyle(element).getPropertyValue("--board-occluded-bottom")) || 0
  );
}

/** Pixels at the top and left of the board that floating page panels cover. */
function occludedStart(element: Element) {
  const style = getComputedStyle(element);
  return {
    top: Number.parseFloat(style.getPropertyValue("--board-occluded-top")) || 0,
    left: Number.parseFloat(style.getPropertyValue("--board-occluded-left")) || 0,
  };
}

/** The part of the board that no page panel covers, in px relative to the board element. */
export function visibleArea(element: Element) {
  const { top, left } = occludedStart(element);
  const width = Math.max(80, element.clientWidth - occludedRight(element) - left);
  const height = Math.max(80, element.clientHeight - occludedBottom(element) - top);
  return { x: left, y: top, width, height };
}

/**
 * What a fit frames. Phones skip the empty lower part of a host zone: every part and each
 * zone header (kind, size and price) stay in view, so the parts are large enough to read.
 */
function fitBounds(model: BoardModel, narrow: boolean) {
  const all = model.scene.bounds();
  if (!narrow || !all) return all;
  const rects = [...model.scene.nodes.values()].map((node) =>
    node.kind === "zone" ? { x: node.x, y: node.y, w: node.w, h: Math.min(node.h, 40) } : node,
  );
  const x = Math.min(...rects.map((rect) => rect.x)),
    y = Math.min(...rects.map((rect) => rect.y));
  return {
    x,
    y,
    w: Math.max(...rects.map((rect) => rect.x + rect.w)) - x,
    h: Math.max(...rects.map((rect) => rect.y + rect.h)) - y,
  };
}

/** The camera that frames the bounds in the visible area of the board element. */
function frameVisible(element: Element, bounds: Parameters<typeof frameBounds>[0]) {
  const area = visibleArea(element);
  const camera = frameBounds(
    bounds,
    area.width,
    area.height,
    Math.min(element.clientWidth < 640 ? 16 : 56, area.width / 8, area.height / 8),
  );
  return { ...camera, x: camera.x + area.x, y: camera.y + area.y };
}

/** True when a 144 x 88 part at x, y keeps a clear gap from every other part. */
function freeSpot(model: BoardModel, x: number, y: number) {
  return ![...model.scene.nodes.values()].some(
    (node) =>
      node.kind === "part" &&
      x < node.x + node.w + 24 &&
      x + 144 + 24 > node.x &&
      y < node.y + node.h + 24 &&
      y + 88 + 24 > node.y,
  );
}

function labelText(text: string, values: Readonly<Record<string, string | number>>) {
  return text.replace(/\{(\w+)\}/g, (original, key: string) => String(values[key] ?? original));
}

type Readable<T> = { subscribe(callback: (value: T) => void): () => void; peek(): T };
function useValue<T>(value: Readable<T>): T {
  return useSyncExternalStore(
    useCallback((notify) => value.subscribe(notify), [value]),
    () => value.peek(),
    () => value.peek(),
  );
}

/** What a page can ask of the board in game chrome. */
export interface BoardApi {
  /** Place a part where it most likely helps and select it. Returns its id. */
  add(type: string): string | null;
  /** Start a tray drag from a pointer down on a tray tile. A short press stays a click. */
  drag(type: string, event: PointerEvent): void;
  /** A calm attention cue on a trace or part, or null to clear it. */
  hint(target: { linkId?: string; nodeId?: string } | null): void;
  /** The spot `add` would use. */
  suggest(type: string): PlacementTarget;
  fit(): void;
  /** Fly the camera to one part (zoom 1 to 1.5) in the visible area. False when it is absent. */
  show(id: string): boolean;
  /** Fit again after the visible area changed, unless the player moved the camera. */
  refit(): void;
  /**
   * The longest straight run of a trace, as two points in viewport px, or null when the
   * trace is absent. The page draws guides over it.
   */
  traceSegment(id: string): { a: Point; b: Point } | null;
  zoom(direction: "in" | "out"): void;
  importFile(): void;
  exportFile(): void;
  saveLocal(): void;
  /**
   * Open the parts list or the key help over the board, or close the open panel.
   * "commands" opens the command palette and "add" its part search (phones: full screen).
   */
  openPanel(panel: "parts" | "help" | "commands" | "add" | null): void;
}

export function BoardControls({
  model,
  save,
  title,
  allowedParts,
  fixedTopology = false,
  primaryActions = true,
  metrics,
  trafficSource,
  span,
  running = false,
  speed = 1,
  onPaused,
  toolbar,
  fileMenu,
  syncStatus,
  labels = defaultBoardLabels,
  propertyLabels,
  portLabels,
  focusPart,
  guidedTrace,
  chrome = "full",
  api,
  onStatus,
  chainAdds = false,
  viewControls = true,
  onPanel,
  linkLock,
  prices,
}: {
  model: BoardModel;
  save: () => Promise<void>;
  title: string;
  allowedParts?: readonly string[];
  fixedTopology?: boolean;
  primaryActions?: boolean;
  metrics?: ReadonlyMap<string, PartGauge>;
  trafficSource?: TrafficSource | null;
  span?: Span;
  running?: boolean;
  speed?: number;
  onPaused?: () => void;
  toolbar?: ReactNode;
  fileMenu?: (actions: ReactNode) => ReactNode;
  syncStatus?: ReactNode;
  labels?: BoardLabels;
  propertyLabels?: BoardPropertyLabels;
  portLabels?: BoardPortLabels;
  /** Select this part when the board opens; on wide screens also open its settings. */
  focusPart?: string | undefined;
  guidedTrace?: string | undefined;
  /** "game" shows only the board and a small view cluster; the page owns the rest. */
  chrome?: "full" | "game";
  /** Lets the page add parts, start tray drags and show hints. */
  api?: { current: BoardApi | null };
  /** Board messages (errors, connect help) for a page that draws its own status line. */
  onStatus?: (message: string) => void;
  /** A tapped part goes after the selected part and connects to it. For free building. */
  chainAdds?: boolean;
  /** False when the page draws its own undo, redo and zoom controls. */
  viewControls?: boolean;
  /** Tells the page when a board panel (parts list, key help) opens or closes. */
  onPanel?: (panel: string | null) => void;
  /** The level link lock (`limits.linkLock`) for the trace settings. */
  linkLock?: LinkLockPolicy | null;
  /**
   * The level price table. A host zone shows its monthly price from it. Without it the board
   * uses the default table, which has the same host prices.
   */
  prices?: PriceTable;
}) {
  const game = chrome === "game";
  useValue(model.scene.revision);
  useValue(model.historyRevision);
  const tuneErrors = useValue(model.tuneErrors);
  const selection = useValue(model.selection),
    camera = useValue(model.camera),
    tool = useValue(model.tool);
  const documentReadOnly = useValue(model.readOnly),
    editingEnabled = useValue(model.editingEnabled),
    announcement = useValue(model.announcement);
  const readOnly = documentReadOnly || !editingEnabled;
  const host = useRef<HTMLDivElement>(null);
  const mirror = useRef<HTMLDivElement>(null);
  const boardRenderer = useRef<ReturnType<typeof boardView> | null>(null);
  const trafficState = useRef({ trafficSource, span, running, speed });
  trafficState.current = { trafficSource, span, running, speed };
  const metricsRef = useRef(metrics);
  metricsRef.current = metrics;
  const fileInput = useRef<HTMLInputElement>(null);
  const [panel, setPanel] = useState<"add" | "parts" | "inspect" | "help" | "ports" | null>(null);
  const { t } = useMessages();
  // Loads the player's keys when the board opens, so the first key press uses them.
  useKeyOverrides();
  const [palette, setPalette] = useState<PaletteMode | null>(null);
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  // Keyboard connect (C, arrow, Enter): the picked target, or a ghost with no part there.
  const [pick, setPickState] = useState<ConnectPick | null>(null);
  const pickRef = useRef<ConnectPick | null>(null);
  const setPick = useCallback((value: ConnectPick | null) => {
    pickRef.current = value;
    setPickState(value);
  }, []);
  // The part that a quick add from the connect ghost links to.
  const chainFrom = useRef<string | null>(null);
  const onPanelRef = useRef(onPanel);
  onPanelRef.current = onPanel;
  useEffect(() => onPanelRef.current?.(panel), [panel]);
  const [search, setSearch] = useState(""),
    [status, setStatus] = useState("");
  const [portPair, setPortPair] = useState<{ from: string; to: string } | null>(null);
  const [placing, setPlacing] = useState<string | null>(null);
  const placingRef = useRef<string | null>(null);
  const cancelTrayDrag = useRef<(() => void) | null>(null);
  const draggingPart = useRef(false);
  placingRef.current = placing;
  const selected = [...selection].flatMap((id) => {
    const node = model.scene.nodes.get(id);
    return node ? [node] : [];
  });
  const first = selected[0];
  const replicaDelays = first ? model.replicaDelays(first.id) : undefined;
  const selectedLink = [...selection].find((id) => model.scene.links.has(id));
  const perform = useCallback(
    (action: () => void) => {
      try {
        setStatus("");
        action();
      } catch (error) {
        setStatus(!model.queueV2 && error instanceof Error ? error.message : labels.changeFailed);
      }
    },
    [labels, model],
  );
  const fitted = useRef<{ x: number; y: number; zoom: number } | null>(null);
  // A fit flies the camera for up to 700 ms. A refit in that time follows the new area.
  const fittedAt = useRef(0);
  const fit = useCallback(
    (options?: { instant?: boolean }) => {
      const element = host.current;
      if (!element) return;
      const camera = frameVisible(element, fitBounds(model, element.clientWidth < 640));
      fitted.current = camera;
      fittedAt.current = performance.now();
      const view = boardRenderer.current;
      if (view && !options?.instant) void view.flyTo(camera);
      else model.camera.value = camera;
    },
    [model],
  );
  /** Fits the board when a part is out of view, so a new part never lands off screen. */
  const reveal = useCallback(
    (id: string) => {
      const element = host.current,
        node = model.scene.nodes.get(id);
      if (!element || !node) return;
      const camera = model.camera.peek();
      const a = worldToScreen({ x: node.x, y: node.y }, camera),
        b = worldToScreen({ x: node.x + node.w, y: node.y + node.h }, camera);
      const area = visibleArea(element);
      if (
        a.x < area.x + 8 ||
        a.y < area.y + 8 ||
        b.x > area.x + area.width - 8 ||
        b.y > area.y + area.height - 8
      )
        fit();
    },
    [model, fit],
  );
  // Keep the board fitted when its area changes (a report opens, the window turns),
  // unless the player has moved the camera since the last fit.
  const refit = useCallback(() => {
    const current = model.camera.peek(),
      last = fitted.current;
    if (
      !last ||
      performance.now() - fittedAt.current < 900 ||
      (current.x === last.x && current.y === last.y && current.zoom === last.zoom)
    )
      fit();
  }, [model, fit]);
  useEffect(() => {
    const element = host.current;
    if (!element) return;
    let width = element.clientWidth,
      height = element.clientHeight;
    const observer = new ResizeObserver(() => {
      if (element.clientWidth === width && element.clientHeight === height) return;
      width = element.clientWidth;
      height = element.clientHeight;
      refit();
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, [refit]);
  const center = useCallback((): Point => {
    const element = host.current;
    const area = element ? visibleArea(element) : { x: 0, y: 0, width: 0, height: 0 };
    return screenToWorld(
      { x: area.x + area.width / 2, y: area.y + area.height / 2 },
      model.camera.peek(),
    );
  }, [model]);
  /** The context menu at a screen point, or at the selected part. */
  const openMenu = useCallback(
    (at?: Point) => {
      const element = host.current;
      if (!element) return;
      let point = at;
      if (!point) {
        const node = model.scene.nodes.get([...model.selection.peek()][0] ?? "");
        point = node
          ? worldToScreen({ x: node.x + node.w / 2, y: node.y + node.h / 2 }, model.camera.peek())
          : { x: element.clientWidth / 2, y: element.clientHeight / 2 };
      }
      setMenu({ x: point.x, y: point.y });
    },
    [model],
  );
  // Without a pointer, a new part goes where it most likely helps: onto the trace that
  // feeds the hottest part, else onto a free spot near the middle of the view.
  const suggest = useCallback(
    (type: string, onTraces = true): PlacementTarget => {
      const heat = (id: string) => {
        const gauge = metricsRef.current?.get(id);
        return gauge ? Math.max(gauge.cpu, gauge.err, gauge.queue > 0 ? 50 : 0) : 0;
      };
      let best: { id: string; points: readonly Point[]; score: number } | undefined;
      for (const trace of onTraces ? placementTraces(model, type) : []) {
        const link = model.scene.links.get(trace.id);
        const score = trace.id === guidedTrace ? Infinity : link ? heat(link.to.node) : 0;
        if (!best || score > best.score) best = { ...trace, score };
      }
      if (best && best.points.length > 1) {
        let length = 0;
        const parts = best.points.slice(1).map((point, index) => {
          const from = best.points[index] as Point;
          const size = Math.hypot(point.x - from.x, point.y - from.y);
          length += size;
          return { from, to: point, size };
        });
        let left = length / 2;
        for (const part of parts) {
          if (left <= part.size) {
            const t = part.size ? left / part.size : 0;
            const x = part.from.x + (part.to.x - part.from.x) * t;
            const y = part.from.y + (part.to.y - part.from.y) * t;
            return {
              type,
              point: { x: Math.round(x - 72), y: Math.round(y - 44) },
              linkId: best.id,
            };
          }
          left -= part.size;
        }
      }
      const middle = center();
      const free = (x: number, y: number) => freeSpot(model, x, y);
      for (let ring = 0; ring < 8; ring++)
        for (const [dx, dy] of [
          [0, 0],
          [1, 0],
          [0, 1],
          [-1, 0],
          [0, -1],
          [1, 1],
          [-1, 1],
          [1, -1],
          [-1, -1],
        ] as const) {
          const x = Math.round(middle.x - 72 + dx * ring * 272),
            y = Math.round(middle.y - 44 + dy * ring * 136);
          if (free(x, y)) return { type, point: { x, y }, linkId: null };
        }
      return placementTarget(model, type, middle);
    },
    [model, center, guidedTrace],
  );
  const place = useCallback(
    (point: Point | PlacementTarget): boolean => {
      const type = placingRef.current;
      if (!type) return false;
      perform(() => {
        if (fixedTopology) throw new Error(labels.fixedParts);
        const target = "type" in point ? point : placementTarget(model, type, point);
        const link = [...model.selection.peek()].find((id) => model.scene.links.has(id));
        if (link && !model.queueV2 && !("type" in point)) model.splice(type, link, target.point);
        else placePart(model, target);
      });
      setPlacing(null);
      placingRef.current = null;
      return true;
    },
    [model, perform, fixedTopology, labels],
  );
  const connect = useCallback(
    (from: string, to: string) => {
      perform(() => {
        if (fixedTopology) throw new Error(labels.fixedConnections);
        if (model.queueV2) {
          if (!portLabels || model.connectionChoices(from, to).length === 0)
            throw new Error(labels.changeFailed);
          setPortPair({ from, to });
          setPanel("ports");
          model.tool.value = "select";
          return;
        }
        model.connect(from, to);
        model.tool.value = "select";
        model.select([to]);
        setStatus(labels.connected);
      });
    },
    [model, perform, fixedTopology, labels, portLabels],
  );
  // Prices and unit words for the board text. They change without a new renderer.
  const priceItems = (prices ?? defaultPrices).items;
  const readsUnit = t("board.unit.reads"),
    writesUnit = t("board.unit.writes"),
    hitsUnit = t("board.unit.hits");
  const boardText = useMemo<BoardDisplay>(
    () => ({
      prices: priceItems,
      units: { reads: readsUnit, writes: writesUnit, hits: hitsUnit },
    }),
    [priceItems, readsUnit, writesUnit, hitsUnit],
  );
  const boardTextRef = useRef(boardText);
  boardTextRef.current = boardText;
  const partText = useMemo<BoardDisplay>(
    () =>
      model.queueV2
        ? { partTitle: labels.partTitle, partDetail: () => "" }
        : labels.partDetail
          ? { partTitle: labels.partTitle, partDetail: labels.partDetail }
          : { partTitle: labels.partTitle },
    [model, labels.partTitle, labels.partDetail],
  );
  const partTextRef = useRef(partText);
  partTextRef.current = partText;
  useEffect(() => {
    const element = host.current;
    if (!element) return;
    const view = boardView(element, model, rendererChoice, undefined, undefined, {
      ...partTextRef.current,
      ...boardTextRef.current,
    });
    boardRenderer.current = view;
    view.trafficSource(trafficState.current.trafficSource, trafficState.current.span);
    view.trafficControl(trafficState.current.running, trafficState.current.speed);
    const removePointers = attachPointers(element, model, {
      preview: view.preview,
      connect,
      place,
      context: (point, node) => {
        if (node) model.select([node]);
        openMenu(worldToScreen(point, model.camera.peek()));
      },
    });
    fit({ instant: true });
    return () => {
      removePointers();
      cancelTrayDrag.current?.();
      view.destroy();
      boardRenderer.current = null;
    };
  }, [model, connect, fit, place, openMenu]);
  // Part names follow the page language. A new name list redraws the board, not a new view.
  useEffect(() => {
    boardRenderer.current?.display({ ...partText, ...boardText });
  }, [partText, boardText]);
  // The picked connect target leaves when the tool changes.
  useEffect(() => {
    if (tool !== "connect") setPick(null);
  }, [tool, setPick]);
  const hinted = useRef(false);
  useEffect(() => {
    const view = boardRenderer.current as {
      hint?: (target: { nodeId: string } | null) => void;
    } | null;
    if (pick && "to" in pick) {
      view?.hint?.({ nodeId: pick.to });
      hinted.current = true;
    } else if (hinted.current) {
      view?.hint?.(null);
      hinted.current = false;
    }
  }, [pick]);
  useEffect(() => {
    boardRenderer.current?.trafficSource(trafficSource, span);
  }, [trafficSource, span]);
  useEffect(() => {
    const view = boardRenderer.current;
    if (!view) return;
    let current = true;
    view.trafficControl(running, speed);
    if (!running && onPaused)
      void view.whenPaused().then(() => {
        if (current) onPaused();
      });
    return () => {
      current = false;
    };
  }, [running, speed, onPaused]);
  useEffect(() => {
    boardRenderer.current?.metrics(metrics ?? new Map());
  }, [metrics]);
  useEffect(() => {
    if (!draggingPart.current)
      boardRenderer.current?.placement(placing ? suggest(placing) : undefined);
  }, [placing, suggest]);

  useEffect(() => {
    if (!focusPart || !model.scene.nodes.has(focusPart)) return;
    model.select([focusPart]);
    if ((host.current?.clientWidth ?? 0) >= 720) setPanel("inspect");
  }, [model, focusPart]);
  const download = useCallback(() => {
    const url = URL.createObjectURL(
      new Blob([JSON.stringify(exportDocument(model.doc), null, 2)], { type: "application/json" }),
    );
    const link = document.createElement("a");
    link.href = url;
    link.download = "board.cogore.json";
    link.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
    setStatus(labels.exported);
  }, [model, labels]);
  const addPart = useCallback(
    (type: string) => {
      let id: string | null = null;
      // When building freely, the new part goes to the right of the selected part
      // and connects to it. In levels it goes onto the trace that needs it most.
      const from = chainAdds
        ? [...model.selection.peek()].find((key) => model.scene.nodes.get(key)?.kind === "part")
        : undefined;
      perform(() => {
        if (fixedTopology) throw new Error(labels.fixedParts);
        const source = from && !model.queueV2 ? model.scene.nodes.get(from) : undefined;
        const spot =
          source &&
          [0, 1, -1, 2, -2, 3]
            .map((row) => ({ x: source.x + source.w + 128, y: source.y + row * 136 }))
            .find((point) => freeSpot(model, point.x, point.y));
        // Free building never drops a tapped part into a trace. Only a drag does that.
        const target: PlacementTarget = spot
          ? { type, point: spot, linkId: null }
          : suggest(type, !chainAdds);
        const placed = placePart(model, target);
        id = placed;
        if (spot && source && model.canConnect(source.id, placed)) model.connect(source.id, placed);
      });
      if (id) {
        model.select([id]);
        reveal(id);
      }
      return id;
    },
    [model, perform, suggest, reveal, fixedTopology, labels, chainAdds],
  );
  const showNode = useCallback(
    (id: string) => {
      const element = host.current,
        node = model.scene.nodes.get(id);
      if (!element || !node) return false;
      const area = visibleArea(element),
        zoom = Math.min(1.5, Math.max(1, model.camera.peek().zoom));
      const camera = {
        zoom,
        x: area.x + area.width / 2 - (node.x + node.w / 2) * zoom,
        y: area.y + area.height / 2 - (node.y + node.h / 2) * zoom,
      };
      const view = boardRenderer.current;
      if (view) void view.flyTo(camera);
      else model.camera.value = camera;
      return true;
    },
    [model],
  );
  const zoomBy = useCallback(
    (factor: number) => {
      const element = host.current;
      if (!element) return;
      const view = boardRenderer.current;
      if (view) void view.zoomBy(factor);
      else {
        const camera = model.camera.peek();
        model.camera.value = zoomAt(
          camera,
          { x: element.clientWidth / 2, y: element.clientHeight / 2 },
          camera.zoom * factor,
        );
      }
    },
    [model],
  );
  /** True on the play page, which runs the run keys itself. */
  const pageRuns = () => Boolean(host.current?.closest("section.game"));
  /** Sends the default key of a page command to the page. True when the page took it. */
  const runPageCommand = useCallback((id: string) => {
    const element = host.current,
      init = pageKey(id, isMac());
    if (!element || !init) return false;
    const event = new KeyboardEvent("keydown", { ...init, bubbles: true, cancelable: true });
    forwarded.add(event);
    return !element.dispatchEvent(event);
  }, []);
  const runCommand = useCallback(
    (id: string): boolean => {
      const context: CommandContext = {
        model,
        game,
        fixedTopology,
        allowedParts,
        setPanel: (value) =>
          setPanel((old) =>
            typeof value === "function" ? (value(old) as typeof old) : (value as typeof old),
          ),
        openPalette: (mode, from) => {
          chainFrom.current = from ?? null;
          setMenu(null);
          setPalette(mode);
        },
        openMenu: () => openMenu(),
        focusInspector: () => {
          const target = document.querySelector("[data-board-inspect]");
          const field = target?.querySelector<HTMLElement>(
            "input:not(:disabled), button:not(:disabled)",
          );
          field?.focus();
          host.current?.dispatchEvent(
            new CustomEvent("cogore:board-command", { detail: id, bubbles: true }),
          );
          return Boolean(field);
        },
        fit: (ids) => {
          if (!ids) return fit();
          const element = host.current,
            bounds = model.scene.bounds(ids);
          if (!element || !bounds) return fit();
          const camera = frameVisible(element, bounds);
          const view = boardRenderer.current;
          if (view) void view.flyTo(camera);
          else model.camera.value = camera;
        },
        zoomBy,
        actualSize: () => zoomBy(1 / model.camera.peek().zoom),
        download,
        snapshot: () => void save().then(() => setStatus(labels.saved)),
        addNote: () => {
          model.addNote(center());
          if (!game) setPanel("inspect");
        },
        addPart,
        connect,
        cancelPlacing: () => {
          if (!placingRef.current) return false;
          setPlacing(null);
          placingRef.current = null;
          return true;
        },
        connectPick: { get: () => pickRef.current, set: setPick },
      };
      return runBoardCommand(id, context);
    },
    [
      model,
      fit,
      download,
      save,
      center,
      connect,
      fixedTopology,
      labels,
      game,
      allowedParts,
      addPart,
      zoomBy,
      openMenu,
      setPick,
    ],
  );
  useEffect(() => {
    if (!api) return;
    api.current = {
      add: addPart,
      drag: (type, event) => {
        const element = host.current;
        if (readOnly || fixedTopology || !element) return;
        cancelTrayDrag.current?.();
        // A drop on a page panel over the board (top bar, mission card, dock) places nothing.
        let open = true;
        const release = (up: PointerEvent) => {
          if (up.pointerId !== event.pointerId) return;
          window.removeEventListener("pointerup", release, true);
          const below = document.elementFromPoint(up.clientX, up.clientY);
          open = !below || element.contains(below);
        };
        window.addEventListener("pointerup", release, true);
        const guide = guidedTrace && model.canSplice(type, guidedTrace) ? suggest(type) : null;
        cancelTrayDrag.current = beginTrayDrag(event, element, model, type, {
          start: () => {
            draggingPart.current = true;
          },
          preview: (target) => boardRenderer.current?.placement(target && guide ? guide : target),
          commit: (target) => {
            if (!open) return;
            perform(() => {
              model.select([placePart(model, guide ?? target)]);
            });
          },
          end: () => {
            draggingPart.current = false;
            boardRenderer.current?.placement(undefined);
          },
        });
      },
      hint: (target) =>
        (boardRenderer.current as { hint?: (value: typeof target) => void } | null)?.hint?.(target),
      suggest,
      fit: () => fit(),
      show: showNode,
      refit,
      traceSegment: (id) => {
        const element = host.current;
        if (!element || !model.scene.links.has(id)) return null;
        const points = tracePoints(model, id);
        let best: { a: Point; b: Point } | null = null,
          length = -1;
        for (let index = 1; index < points.length; index++) {
          const a = points[index - 1] as Point,
            b = points[index] as Point;
          const size = Math.hypot(b.x - a.x, b.y - a.y);
          if (size > length) {
            length = size;
            best = { a, b };
          }
        }
        if (!best) return null;
        const box = element.getBoundingClientRect(),
          camera = model.camera.peek();
        const screen = (point: Point) => {
          const at = worldToScreen(point, camera);
          return { x: at.x + box.left, y: at.y + box.top };
        };
        return { a: screen(best.a), b: screen(best.b) };
      },
      zoom: (direction) => {
        runCommand(direction === "in" ? "zoomIn" : "zoomOut");
      },
      importFile: () => {
        if (!readOnly && !fixedTopology) fileInput.current?.click();
      },
      exportFile: download,
      saveLocal: () => {
        void save()
          .then(() => setStatus(labels.saved))
          .catch(() => setStatus(labels.saveFailed));
      },
      openPanel: (value) => {
        if (value === "commands" || value === "add") {
          setMenu(null);
          setPalette(value);
        } else setPanel(value);
      },
    };
    return () => {
      api.current = null;
    };
  }, [
    api,
    guidedTrace,
    model,
    perform,
    suggest,
    fit,
    refit,
    fixedTopology,
    readOnly,
    labels,
    download,
    runCommand,
    save,
    addPart,
    showNode,
  ]);
  const handleKey = (event: React.KeyboardEvent) => {
    // A forwarded run key is for the page. The board sent it.
    if (event.defaultPrevented || forwarded.has(event.nativeEvent)) return;
    const target = event.target;
    const mirrorItem = target instanceof Element && target.closest('[role="treeitem"]');
    if (target !== host.current && !(mirrorItem && mirror.current?.contains(mirrorItem))) return;
    const keys = { mac: isMac(), editable: isEditableTarget(event.target) };
    const command = keyCommand(event.nativeEvent, { ...keys, overrides: keyOverrides() });
    // The play page runs its default run keys. A default key that the player moved to
    // another command must not run there, and a new key is sent on as the default key.
    const plain = keyCommand(event.nativeEvent, keys);
    if (plain && pageCommands.has(plain.id) && plain.id !== command?.id) event.preventDefault();
    if (!command || command.global) return;
    if (pageCommands.has(command.id)) {
      if (plain?.id !== command.id) {
        event.preventDefault();
        runPageCommand(command.id);
      }
      return;
    }
    perform(() => {
      if (runCommand(command.id)) event.preventDefault();
    });
  };
  useEffect(() => {
    const globalKey = (event: KeyboardEvent) => {
      if (event.defaultPrevented) return;
      // While a modal dialog is open, its keys (Escape too) belong to it, even when
      // focus fell back to the page body.
      if (modalOpen()) return;
      const command = keyCommand(event, {
        mac: isMac(),
        globalOnly: true,
        overrides: keyOverrides(),
      });
      if (!command) return;
      perform(() => {
        if (runCommand(command.id)) event.preventDefault();
      });
    };
    window.addEventListener("keydown", globalKey);
    return () => window.removeEventListener("keydown", globalKey);
  }, [perform, runCommand]);
  const selectItem = (id: string) => {
    const source = [...model.selection.peek()][0];
    if (model.tool.peek() === "connect" && source && source !== id) connect(source, id);
    else model.select([id]);
  };
  const closeFileMenu = (element: HTMLElement) => {
    const details = element.closest("details");
    if (details) {
      details.open = false;
      details.querySelector("summary")?.focus();
    }
  };
  const pickName = (id: string) => {
    const node = model.scene.nodes.get(id);
    return node ? node.label || labels.partTitle(node.type, node.id) : "";
  };
  const pickText = !pick
    ? ""
    : "to" in pick
      ? t("keys.connectTo", { name: pickName(pick.to) })
      : t("keys.connectGhost");
  const statusText = documentReadOnly
    ? labels.update
    : tuneErrors.length > 0
      ? labelText(labels.tuneChanged, { fields: tuneErrors.join(", ") })
      : pickText ||
        status ||
        announcement ||
        (tool === "connect" ? labels.selectTarget : placing ? labels.placeHelp : "");
  useEffect(() => onStatus?.(statusText), [onStatus, statusText]);
  /** False for a command with no handler on this screen. The help sheet says "Not yet". */
  const handledHere = (id: string) =>
    !(id in commandExemptions) && (!pageCommands.has(id) || pageRuns());
  const canRun = (id: string) =>
    handledHere(id) &&
    !(editCommands.has(id) && (readOnly || (fixedTopology && id !== "undo" && id !== "redo")));
  const menuIds = () => {
    const hasPart = [...model.selection.peek()].some(
      (id) => model.scene.nodes.get(id)?.kind === "part",
    );
    return [
      ...(hasPart
        ? ["inspect", "connect", "duplicate", "delete", "frame"]
        : ["add", "selectAll", "fitAll"]),
      "commands",
      "help",
    ].filter(canRun);
  };
  const paletteParts = (): PalettePart[] =>
    readOnly || fixedTopology
      ? []
      : (allowedParts ?? [...model.catalog.keys()])
          .filter((id) => model.catalog.has(id) && model.canAddPart(id))
          .map((id) => {
            const slot = allowedParts?.indexOf(id) ?? -1;
            return {
              type: id,
              title: labels.partTitle(id),
              help: partInfo(t, id),
              key: slot >= 0 && slot < 9 ? String(slot + 1) : undefined,
            };
          });
  const runPalette = (row: { kind: "command" | "part" | "node"; id: string }) => {
    if (row.kind === "command") {
      if (pageCommands.has(row.id)) runPageCommand(row.id);
      else perform(() => runCommand(row.id));
    } else if (row.kind === "part") {
      const from = chainFrom.current;
      chainFrom.current = null;
      const id = addPart(row.id);
      if (id && from && model.canConnect(from, id)) connect(from, id);
    } else {
      model.select([row.id]);
      showNode(row.id);
    }
  };
  const fileActions = (
    <>
      <button
        type="button"
        disabled={readOnly || fixedTopology}
        onClick={(event) => {
          fileInput.current?.click();
          closeFileMenu(event.currentTarget);
        }}
      >
        <Icon name="upload" />
        {labels.import}
      </button>
      <button
        type="button"
        onClick={(event) => {
          download();
          closeFileMenu(event.currentTarget);
        }}
      >
        <Icon name="download" />
        {labels.export}
      </button>
      <button
        type="button"
        onClick={(event) => {
          closeFileMenu(event.currentTarget);
          void save()
            .then(() => setStatus(labels.saved))
            .catch(() => setStatus(labels.saveFailed));
        }}
      >
        <Icon name="file" />
        {labels.saveLocal}
      </button>
    </>
  );

  return (
    <section
      className={`board-app${game ? " board-game" : ""}`}
      aria-label={title}
      onKeyDown={handleKey}
    >
      {!game && (
        <div className="board-toolbar" role="toolbar" aria-label={labels.controls}>
          <button
            className="board-icon"
            type="button"
            onClick={() => model.undo()}
            disabled={readOnly || !model.undoManager.canUndo()}
            aria-label={labels.undo}
            title={`${labels.undo} (Ctrl Z)`}
          >
            <Icon name="undo" />
          </button>
          <button
            className="board-icon"
            type="button"
            onClick={() => model.redo()}
            disabled={readOnly || !model.undoManager.canRedo()}
            aria-label={labels.redo}
            title={`${labels.redo} (Ctrl Shift Z)`}
          >
            <Icon name="redo" />
          </button>
          <span className="board-toolbar-gap" aria-hidden="true" />
          <button
            className="board-icon"
            type="button"
            onClick={() => setPanel(panel === "parts" ? null : "parts")}
            aria-expanded={panel === "parts"}
            aria-label={labels.parts}
            title={labels.parts}
          >
            <Icon name="list" />
          </button>
          <button
            className="board-icon"
            type="button"
            onClick={() => setPanel(panel === "help" ? null : "help")}
            aria-expanded={panel === "help"}
            aria-label={labels.help}
            title={`${labels.help} (?)`}
          >
            <Icon name="keys" />
          </button>
          <span className="board-toolbar-end">
            {toolbar}
            {fileMenu ? (
              fileMenu(fileActions)
            ) : (
              <details className="board-menu">
                <summary
                  className="board-icon"
                  aria-label={labels.fileMenu}
                  title={labels.fileMenu}
                >
                  <Icon name="file" />
                </summary>
                <div className="board-menu-list">{fileActions}</div>
              </details>
            )}
          </span>
        </div>
      )}
      <div className="board-workspace">
        <div
          ref={host}
          className="board-surface"
          role="application"
          aria-label={labels.system}
          aria-describedby="board-key-help"
          aria-owns="board-structure"
          aria-activedescendant={first ? `board-node-${first.id}` : undefined}
          // biome-ignore lint/a11y/noNoninteractiveTabindex: The editable board is one keyboard stop.
          tabIndex={0}
        />
        <div
          ref={mirror}
          className="sr-only"
          role="tree"
          id="board-structure"
          aria-label={labels.structure}
          data-parts={[...model.scene.nodes.values()].filter((node) => node.kind === "part").length}
          data-connections={model.scene.links.size}
        >
          {[...model.scene.nodes.values()].map((node) => (
            <div
              role="treeitem"
              tabIndex={-1}
              key={node.id}
              id={`board-node-${node.id}`}
              aria-selected={selection.has(node.id)}
            >
              {labelText(labels.nodeSummary, {
                name: node.label || labels.partTitle(node.type, node.id),
                replicas: labels.count("replicas", Number(node.props.replicas ?? 1)),
                connections: labels.count(
                  "connections",
                  model.scene.adjacency.get(node.id)?.size ?? 0,
                ),
              })}
              {node.parent
                ? labelText(labels.parent, {
                    parent: model.scene.nodes.get(node.parent)?.label || node.parent,
                  })
                : ""}
              <ul>
                {[...(model.scene.adjacency.get(node.id) ?? [])].map((id) => {
                  const link = model.scene.links.get(id);
                  if (!link) return null;
                  const target = model.scene.nodes.get(
                    link.from.node === node.id ? link.to.node : link.from.node,
                  );
                  return (
                    <li key={id}>
                      {link.protocol},{" "}
                      {target?.label || labels.partTitle(target?.type ?? "unknown")}
                      {link.cut ? labels.cutSuffix : ""}
                    </li>
                  );
                })}
              </ul>
            </div>
          ))}
        </div>
        <p id="board-key-help" className="sr-only">
          {labels.keyHelp}
        </p>
        {game && (toolbar || fileMenu) && (
          <div className="board-game-tools">
            {toolbar}
            {fileMenu?.(fileActions)}
          </div>
        )}
        {viewControls && (
          <div className="board-zoom">
            {game && (
              <>
                <button
                  className="board-icon"
                  type="button"
                  onClick={() => setPanel(panel === "parts" ? null : "parts")}
                  aria-expanded={panel === "parts"}
                  aria-label={labels.parts}
                  title={labels.parts}
                >
                  <Icon name="list" />
                </button>
                <button
                  className="board-icon"
                  type="button"
                  onClick={() => model.undo()}
                  disabled={readOnly || !model.undoManager.canUndo()}
                  aria-label={labels.undo}
                  title={`${labels.undo} (Ctrl Z)`}
                >
                  <Icon name="undo" />
                </button>
                <button
                  className="board-icon"
                  type="button"
                  onClick={() => model.redo()}
                  disabled={readOnly || !model.undoManager.canRedo()}
                  aria-label={labels.redo}
                  title={`${labels.redo} (Ctrl Shift Z)`}
                >
                  <Icon name="redo" />
                </button>
                <span className="board-toolbar-gap" aria-hidden="true" />
              </>
            )}
            <button
              className="board-icon board-zoom-step"
              type="button"
              aria-label={labels.zoomOut}
              onClick={() => runCommand("zoomOut")}
            >
              <Icon name="minus" />
            </button>
            <output className="board-zoom-step" aria-label={labels.zoom}>
              {Math.round(camera.zoom * 100)}%
            </output>
            <button
              className="board-icon board-zoom-step"
              type="button"
              aria-label={labels.zoomIn}
              onClick={() => runCommand("zoomIn")}
            >
              <Icon name="plus" />
            </button>
            <button
              className="board-icon"
              type="button"
              aria-label={labels.fit}
              title={labels.fit}
              onClick={() => fit()}
            >
              <Icon name="fit" />
            </button>
          </div>
        )}
        {panel && panel !== "help" && (!game || panel === "parts") && (
          <aside
            className="board-panel"
            aria-label={
              panel === "ports"
                ? labels.connect
                : panel === "add"
                  ? labels.addPart
                  : panel === "inspect"
                    ? labels.inspector
                    : panel === "parts"
                      ? labels.boardParts
                      : labels.keyboardHelp
            }
          >
            <div className="board-panel-heading">
              <h2>
                {panel === "ports"
                  ? labels.connect
                  : panel === "add"
                    ? labels.addHeading
                    : panel === "inspect"
                      ? labels.inspector
                      : panel === "parts"
                        ? labels.boardParts
                        : labels.keyboardHelp}
              </h2>
              <button
                className="board-icon"
                type="button"
                onClick={() => setPanel(null)}
                aria-label={labels.closePanel}
              >
                <Icon name="close" />
              </button>
            </div>
            {panel === "ports" && portPair && portLabels && (
              <QueuePorts
                key={`${portPair.from}:${portPair.to}`}
                model={model}
                from={portPair.from}
                to={portPair.to}
                labels={portLabels}
                partTitle={labels.partTitle}
                action={labels.connect}
                disabled={readOnly}
                connect={(choice) =>
                  perform(() => {
                    model.connect(portPair.from, portPair.to, choice.protocol, choice);
                    model.select([portPair.to]);
                    setPanel("parts");
                    setPortPair(null);
                    setStatus(labels.connected);
                  })
                }
              />
            )}
            {panel === "add" && (
              <>
                {[...model.catalog.keys()].filter(
                  (id) => model.canAddPart(id) && (!allowedParts || allowedParts.includes(id)),
                ).length > 8 && (
                  <label>
                    {labels.findPart}
                    <input
                      value={search}
                      onChange={(event) => setSearch(event.target.value)}
                      type="search"
                      autoCapitalize="none"
                      autoCorrect="off"
                      spellCheck={false}
                      enterKeyHint="search"
                    />
                  </label>
                )}
                <ul className="part-list">
                  {[...model.catalog.values()]
                    .filter(
                      (part) =>
                        model.canAddPart(part.id) &&
                        (!allowedParts || allowedParts.includes(part.id)) &&
                        `${labels.partTitle(part.id)} ${part.id}`
                          .toLowerCase()
                          .includes(search.toLowerCase()),
                    )
                    .map((part) => (
                      <li key={part.id}>
                        <button
                          type="button"
                          onPointerDown={(event) => {
                            if (readOnly || fixedTopology || !host.current) return;
                            cancelTrayDrag.current?.();
                            cancelTrayDrag.current = beginTrayDrag(
                              event.nativeEvent,
                              host.current,
                              model,
                              part.id,
                              {
                                start: () => {
                                  draggingPart.current = true;
                                  setPanel(null);
                                  setPlacing(part.id);
                                },
                                preview: (target) => boardRenderer.current?.placement(target),
                                commit: (target) => perform(() => placePart(model, target)),
                                end: () => {
                                  draggingPart.current = false;
                                  setPlacing(null);
                                  placingRef.current = null;
                                },
                              },
                            );
                          }}
                          onClick={() => {
                            setPlacing(part.id);
                            setPanel(null);
                          }}
                          disabled={readOnly}
                          // The name is the part; its help is the description, so a
                          // screen reader and a search by name both find "Redis cache".
                          aria-label={labels.partTitle(part.id)}
                          aria-describedby={
                            partInfo(t, part.id) ? `part-help-${part.id}` : undefined
                          }
                        >
                          <span className="part-list-name">{labels.partTitle(part.id)}</span>
                          {partInfo(t, part.id) && (
                            <span className="part-list-help" id={`part-help-${part.id}`}>
                              {partInfo(t, part.id)}
                            </span>
                          )}
                        </button>
                      </li>
                    ))}
                </ul>
              </>
            )}
            {panel === "parts" && (
              <>
                <p>
                  {labelText(labels.partsSummary, {
                    parts: labels.count(
                      "parts",
                      [...model.scene.nodes.values()].filter((node) => node.kind === "part").length,
                    ),
                    connections: labels.count("connections", model.scene.links.size),
                  })}
                </p>
                <ul className="part-list">
                  {[...model.scene.nodes.values()].map((node) => (
                    <li key={node.id}>
                      <button
                        type="button"
                        aria-pressed={selection.has(node.id)}
                        data-part-id={node.id}
                        onClick={() => {
                          selectItem(node.id);
                          // A game page shows the settings itself, so the list steps aside.
                          if (game) setPanel(null);
                        }}
                      >
                        {node.label || labels.partTitle(node.type, node.id)}
                        <span>
                          {labels.count(
                            "connections",
                            model.scene.adjacency.get(node.id)?.size ?? 0,
                          )}
                        </span>
                      </button>
                    </li>
                  ))}
                </ul>
                <h3>{labels.traces}</h3>
                <ul className="part-list">
                  {[...model.scene.links].map(([id, link]) => (
                    <li key={id}>
                      <button
                        type="button"
                        aria-pressed={selection.has(id)}
                        data-link-id={id}
                        onClick={() => {
                          model.select([id]);
                          setPanel(game ? null : "inspect");
                        }}
                      >
                        {labelText(labels.traceNames, {
                          from: labels.partTitle(model.scene.nodes.get(link.from.node)?.type ?? ""),
                          to: labels.partTitle(model.scene.nodes.get(link.to.node)?.type ?? ""),
                        })}
                        <span>{link.protocol}</span>
                      </button>
                    </li>
                  ))}
                </ul>
              </>
            )}
            {panel === "inspect" &&
              (first ? (
                <>
                  <label>
                    {labels.name}
                    <input
                      aria-label={labels.partName}
                      autoComplete="off"
                      enterKeyHint="done"
                      defaultValue={first.label || labels.partTitle(first.type, first.id)}
                      key={first.id}
                      disabled={model.isLocked(first.id) || readOnly}
                      onBlur={(event) => {
                        // A translated fallback is display text, not a user-authored name.
                        if (
                          labels !== defaultBoardLabels &&
                          !first.label &&
                          event.target.value === labels.partTitle(first.type, first.id)
                        )
                          return;
                        perform(() => model.rename(first.id, event.target.value));
                      }}
                    />
                  </label>
                  {partInfo(t, first.type) && (
                    <p className="board-part-help">{partInfo(t, first.type)}</p>
                  )}
                  {replicaDelays && (
                    <p>{labelText(labels.copyDelays, { delays: replicaDelays.join(", ") })}</p>
                  )}
                  {!fixedTopology && !model.queueV2 && first.kind === "part" && (
                    <label>
                      {labels.host}
                      <select
                        aria-label={labels.host}
                        value={first.parent ?? ""}
                        disabled={model.isLocked(first.id) || readOnly}
                        onChange={(event) =>
                          perform(() => model.setParent(first.id, event.target.value || null))
                        }
                      >
                        <option value="">{labels.noHost}</option>
                        {[...model.scene.nodes.values()]
                          .filter((node) => node.kind === "zone")
                          .map((node) => (
                            <option key={node.id} value={node.id}>
                              {node.label || node.id}
                            </option>
                          ))}
                      </select>
                    </label>
                  )}
                  {Object.entries(
                    model.catalog.get(
                      first.type === "zone.host"
                        ? String(first.props.priceItem ?? "host.vps.2-8")
                        : first.type,
                    )?.props ?? {},
                  )
                    .filter(([key, prop]) => prop.editable && model.propertySpec(first.id, key))
                    .map(([key, prop]) => (
                      <PropertyField
                        key={`${first.id}:${key}`}
                        name={key}
                        labels={propertyLabels?.[first.type]?.[key]}
                        spec={model.propertySpec(first.id, key) ?? prop}
                        value={first.props[key]}
                        disabled={
                          readOnly ||
                          [...selection].some(
                            (id) => model.scene.nodes.has(id) && !model.canSetProperty(id, key),
                          )
                        }
                        commit={(value) => perform(() => model.setProperty(selection, key, value))}
                      />
                    ))}
                  <button
                    type="button"
                    disabled={fixedTopology || readOnly}
                    onClick={() => {
                      model.tool.value = "connect";
                      setPanel("parts");
                    }}
                  >
                    {labels.connect}
                  </button>
                  <button
                    type="button"
                    onClick={() => perform(() => model.duplicate(selection))}
                    disabled={model.isLocked(first.id) || readOnly || fixedTopology}
                  >
                    {labels.duplicate}
                  </button>
                  <button
                    type="button"
                    onClick={() => perform(() => model.delete(selection))}
                    disabled={model.isLocked(first.id) || readOnly || fixedTopology}
                  >
                    {labels.deletePart}
                  </button>
                </>
              ) : selectedLink ? (
                model.queueV2 && portLabels ? (
                  <div className="queue-route-inspector">
                    {(() => {
                      const link = model.scene.links.get(selectedLink);
                      if (!link) return null;
                      const from = model.scene.nodes.get(link.from.node),
                        to = model.scene.nodes.get(link.to.node);
                      if (!from || !to) return null;
                      return (
                        <>
                          <p>
                            {labels.partTitle(from.type, from.id)}:{" "}
                            {portLabels.title(from.type, link.from.port)}
                          </p>
                          <p>{portLabels.description(from.type, link.from.port)}</p>
                          <p>
                            {labels.partTitle(to.type, to.id)}:{" "}
                            {portLabels.title(to.type, link.to.port)}
                          </p>
                          <p>{portLabels.description(to.type, link.to.port)}</p>
                          <label className="boolean-field">
                            <input
                              type="checkbox"
                              checked={link.cut}
                              disabled={readOnly}
                              onChange={(event) =>
                                perform(() => model.cut([selectedLink], event.target.checked))
                              }
                            />
                            {labels.connection.cut}
                          </label>
                          <button
                            type="button"
                            disabled={readOnly}
                            onClick={() => perform(() => model.delete([selectedLink]))}
                          >
                            {labels.connection.delete}
                          </button>
                        </>
                      );
                    })()}
                  </div>
                ) : (
                  <ConnectionFields
                    model={model}
                    id={selectedLink}
                    perform={perform}
                    fixedTopology={fixedTopology}
                    labels={labels === defaultBoardLabels ? undefined : labels.connection}
                    linkLock={linkLock}
                  />
                )
              ) : (
                <p>{labels.selectPart}</p>
              ))}
          </aside>
        )}
        {menu && (
          <BoardMenu
            at={menu}
            ids={menuIds()}
            label={t("keys.menu")}
            onClose={() => {
              setMenu(null);
              host.current?.focus({ preventScroll: true });
            }}
            pick={(id) => {
              setMenu(null);
              host.current?.focus({ preventScroll: true });
              perform(() => runCommand(id));
            }}
          />
        )}
        {panel === "help" &&
          createPortal(
            <KeyHelp onClose={() => setPanel(null)} later={(id) => !handledHere(id)} />,
            document.body,
          )}
        {palette &&
          createPortal(
            <CommandPalette
              mode={palette}
              onClose={() => setPalette(null)}
              commandIds={
                palette === "commands"
                  ? commands
                      .filter((command) => !paletteHidden(command.id) && canRun(command.id))
                      .map((command) => command.id)
                  : []
              }
              parts={palette === "find" ? [] : paletteParts()}
              nodes={[...model.scene.nodes.values()].map((node) => ({
                id: node.id,
                title: node.label || labels.partTitle(node.type, node.id),
              }))}
              run={runPalette}
            />,
            document.body,
          )}
      </div>
      <input
        ref={fileInput}
        className="sr-only"
        tabIndex={-1}
        type="file"
        accept=".json,.cogore.json"
        aria-label={labels.importFile}
        onChange={(event) => {
          const file = event.target.files?.[0];
          if (!file) return;
          if (file.size > 5_000_000) {
            setStatus(labels.tooLarge);
            return;
          }
          void file
            .text()
            .then((text) => {
              perform(() => {
                model.importFile(JSON.parse(text));
                fit();
                setStatus(labels.imported);
              });
            })
            .catch(() => setStatus(labels.readFailed));
          event.target.value = "";
        }}
      />
      {!game && (
        <div className="board-bottom" role="toolbar" aria-label={labels.partActions}>
          {placing ? (
            <>
              <span className="board-placing">
                {labelText(labels.placing, { name: labels.partTitle(placing) })}
              </span>
              <button
                className={primaryActions ? "btn btn-primary" : "btn btn-text"}
                type="button"
                onClick={() => placingRef.current && place(suggest(placingRef.current))}
              >
                {labels.place}
              </button>
              <button className="btn btn-text" type="button" onClick={() => setPlacing(null)}>
                {labels.cancel}
              </button>
            </>
          ) : (
            <>
              {!fixedTopology && (
                <>
                  <button
                    className={primaryActions ? "btn btn-primary" : "btn btn-text"}
                    type="button"
                    onClick={() => setPanel(panel === "add" ? null : "add")}
                    aria-expanded={panel === "add"}
                    disabled={readOnly}
                    title={`${labels.addPart} (A)`}
                  >
                    <Icon name="part" />
                    {labels.addPart}
                  </button>
                  <button
                    className="btn btn-text"
                    type="button"
                    disabled={readOnly}
                    onClick={() => {
                      model.tool.value = tool === "connect" ? "select" : "connect";
                      setPanel("parts");
                    }}
                    aria-pressed={tool === "connect"}
                    title={`${labels.connect} (C)`}
                  >
                    <Icon name="connect" />
                    {labels.connect}
                  </button>
                </>
              )}
              <button
                className="btn btn-text"
                type="button"
                onClick={() => setPanel(panel === "inspect" ? null : "inspect")}
                aria-expanded={panel === "inspect"}
                title={`${labels.inspect} (I)`}
              >
                <Icon name="inspect" />
                {labels.inspect}
              </button>
            </>
          )}
        </div>
      )}
      {!(game && onStatus) && (
        <div className="board-footer">
          <p className="board-status" role="status" aria-label={labels.status}>
            {statusText}
          </p>
          {syncStatus}
        </div>
      )}
    </section>
  );
}
