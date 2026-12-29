import type { BoardModel } from "@cogore/board";

export type PaletteMode = "commands" | "add" | "find";
export type Direction = "Left" | "Right" | "Up" | "Down";

/** What a board command can do. Board.tsx gives the real actions; tests give fakes. */
export interface CommandContext {
  model: BoardModel;
  /** The page owns the part picker and the settings (play and sandbox chrome). */
  game: boolean;
  fixedTopology: boolean;
  /** Parts the level allows, in tray order. The hotbar keys use this order. */
  allowedParts?: readonly string[] | undefined;
  setPanel(
    panel: "add" | "inspect" | "help" | null | ((old: string | null) => string | null),
  ): void;
  /** `from`: a quick add from the connect ghost links the new part to this part. */
  openPalette(mode: PaletteMode, from?: string): void;
  openMenu(): void;
  /** Game chrome: move focus to the page inspector. False when the page has none. */
  focusInspector(): boolean;
  fit(ids?: readonly string[]): void;
  zoomBy(factor: number): void;
  actualSize(): void;
  download(): void;
  snapshot(): void;
  addNote(): void;
  addPart(type: string): string | null;
  connect(from: string, to: string): void;
  /** Cancel a part that waits to be placed. False when none waits. */
  cancelPlacing(): boolean;
  /** Keyboard connect: the picked target, or a ghost when no part is in that direction. */
  connectPick: { get(): ConnectPick | null; set(pick: ConnectPick | null): void };
}
export type ConnectPick = { from: string; to: string } | { from: string; ghost: Direction };

/** The run commands of the play page. The page handles their keys; the board forwards them. */
export const pageCommands: ReadonlySet<string> = new Set([
  "toggleRun",
  "slower",
  "faster",
  "normalSpeed",
  "submit",
]);

/**
 * Commands with no handler yet, and why. The command coverage test fails on any command
 * that has neither a handler nor a line here. The help sheet marks them "Not yet".
 */
export const commandExemptions: Readonly<Record<string, string>> = {
  zone: "Zones are drawn only in the level files today. The board has no zone tool.",
  cut: "Partitions come from level events. The board has no cut tool.",
  step: "The play page has no tick step control.",
  stepTen: "The play page has no tick step control.",
  break: "Failure injection is part of level events only.",
  heal: "Failure injection is part of level events only.",
  scrubBack: "The replay has its own time bar. Key scrubbing comes later.",
  scrubAhead: "The replay has its own time bar. Key scrubbing comes later.",
  scrubBackTen: "The replay has its own time bar. Key scrubbing comes later.",
  scrubAheadTen: "The replay has its own time bar. Key scrubbing comes later.",
  lens: "Board lenses are not built.",
  lensOff: "Board lenses are not built.",
  blastRadius: "The blast radius view is not built.",
  minimap: "The minimap is not built.",
  grid: "The board grid has no switch.",
};

const editIds = new Set([
  "add",
  "palette",
  "connect",
  "delete",
  "duplicate",
  "wrap",
  "unwrap",
  "note",
  ...Array.from({ length: 9 }, (_, index) => `hotbar${index + 1}`),
]);

function nearest(
  model: BoardModel,
  from: string | undefined,
  direction: Direction,
  allowed: (id: string) => boolean = () => true,
) {
  const node = from ? model.scene.nodes.get(from) : undefined;
  const candidates = [...model.scene.nodes.values()].filter(
    (other) =>
      other.kind === "part" &&
      other.id !== from &&
      allowed(other.id) &&
      (!node ||
        (direction === "Left"
          ? other.x < node.x
          : direction === "Right"
            ? other.x > node.x
            : direction === "Up"
              ? other.y < node.y
              : other.y > node.y)),
  );
  candidates.sort((a, b) =>
    !node
      ? a.x - b.x
      : Math.hypot(a.x - node.x, a.y - node.y) - Math.hypot(b.x - node.x, b.y - node.y),
  );
  return candidates[0];
}

/**
 * Runs one board command. True when the board handled it (the key event then stops).
 * Page commands and exempt commands return false.
 */
export function runBoardCommand(id: string, context: CommandContext): boolean {
  const { model, game } = context;
  if (context.fixedTopology && editIds.has(id)) return false;
  const ids = model.selection.peek(),
    item = [...ids][0];
  const hotbar = /^hotbar([1-9])$/.exec(id);
  if (hotbar) {
    const type = context.allowedParts?.[Number(hotbar[1]) - 1];
    if (!type) return false;
    context.addPart(type);
    return true;
  }
  switch (id) {
    case "undo":
      model.undo();
      return true;
    case "redo":
      model.redo();
      return true;
    case "add":
    case "palette":
      if (game) context.openPalette("add");
      else context.setPanel("add");
      return true;
    case "commands":
      context.openPalette("commands");
      return true;
    case "find":
      context.openPalette("find");
      return true;
    case "contextMenu":
      context.openMenu();
      return true;
    case "help":
      context.setPanel((old) => (old === "help" ? null : "help"));
      return true;
    case "rename": {
      // Keyboard connect: Enter confirms the picked target, or adds a part at the ghost.
      const pick = context.connectPick.get();
      if (pick && model.tool.peek() === "connect") {
        context.connectPick.set(null);
        if ("to" in pick) context.connect(pick.from, pick.to);
        else if (!context.fixedTopology) context.openPalette("add", pick.from);
        return true;
      }
      if (game) return context.focusInspector();
      context.setPanel("inspect");
      return true;
    }
    case "inspect":
    case "inspectFocus":
      if (game) return context.focusInspector();
      context.setPanel("inspect");
      return true;
    case "select":
      model.tool.value = "select";
      context.connectPick.set(null);
      return true;
    case "hand":
      model.tool.value = "hand";
      return true;
    case "connect":
      model.tool.value = "connect";
      context.connectPick.set(null);
      return true;
    case "delete":
      model.delete(ids);
      return true;
    case "duplicate":
      model.duplicate(ids);
      return true;
    case "wrap":
      model.wrap(ids);
      return true;
    case "unwrap":
      model.unwrap(ids);
      return true;
    case "selectAll":
      model.select(model.scene.nodes.keys());
      return true;
    case "fitAll":
      context.fit();
      return true;
    case "frame":
    case "fitSelection":
      context.fit(ids.size > 0 ? [...ids] : undefined);
      return true;
    case "actualSize":
      context.actualSize();
      return true;
    case "export":
      context.download();
      return true;
    case "snapshot":
      context.snapshot();
      return true;
    case "note":
      context.addNote();
      return true;
    case "zoomIn":
      context.zoomBy(1.25);
      return true;
    case "zoomOut":
      context.zoomBy(0.8);
      return true;
    case "escape":
      if (context.connectPick.get()) context.connectPick.set(null);
      else if (context.cancelPlacing()) {
        // A waiting part is the first layer.
      } else if (model.tool.peek() !== "select") model.tool.value = "select";
      else if (ids.size) model.select([]);
      else context.setPanel(null);
      return true;
  }
  const nudge = /^nudge(Large)?(Left|Right|Up|Down)$/.exec(id);
  if (nudge) {
    const size = nudge[1] ? 80 : 8,
      direction = nudge[2];
    model.move(
      ids,
      direction === "Left" ? -size : direction === "Right" ? size : 0,
      direction === "Up" ? -size : direction === "Down" ? size : 0,
    );
    return true;
  }
  const move = /^(select|extend)(Left|Right|Up|Down)$/.exec(id);
  if (move) {
    const direction = move[2] as Direction;
    // In connect mode an arrow picks the target. Enter connects (C, arrow, Enter).
    // The next arrow walks on from the picked part.
    if (model.tool.peek() === "connect" && item) {
      const pick = context.connectPick.get();
      const from = pick?.from ?? item;
      const next = nearest(
        model,
        pick && "to" in pick ? pick.to : from,
        direction,
        (id) =>
          id !== from &&
          model.canConnect(from, id) &&
          ![...model.scene.links.values()].some(
            (link) => link.from.node === from && link.to.node === id,
          ),
      );
      context.connectPick.set(next ? { from, to: next.id } : { from, ghost: direction });
      return true;
    }
    const next = nearest(model, item, direction);
    if (next) model.select(move[1] === "extend" ? [...ids, next.id] : [next.id]);
    return true;
  }
  return false;
}
