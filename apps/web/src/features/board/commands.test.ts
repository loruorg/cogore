import { BoardModel, canonicalizeBoard, commands, createDocument } from "@cogore/board";
import type { BoardSnapshot, LevelSpec, PartSpec } from "@cogore/schema";
import { describe, expect, it } from "vitest";
import level from "../../../../../packages/content/levels/signal/signal-01.json";
import en from "../../../../../packages/i18n/messages/en.json";
import {
  type CommandContext,
  type ConnectPick,
  commandExemptions,
  pageCommands,
  runBoardCommand,
} from "./commands";

const parts = import.meta.glob<PartSpec>("../../../../../packages/content/catalog/parts/*.json", {
  eager: true,
  import: "default",
});

function setup(game = false) {
  const spec = level as unknown as LevelSpec;
  const model = new BoardModel(
    createDocument(canonicalizeBoard(spec.given as BoardSnapshot)),
    new Map(Object.values(parts).map((part) => [part.id, part])),
    spec,
  );
  model.select(["api"]);
  let pick: ConnectPick | null = null;
  const calls: string[] = [];
  const context: CommandContext = {
    model,
    game,
    fixedTopology: false,
    allowedParts: Array.from({ length: 9 }, () => "cache.redis"),
    setPanel: (panel) => calls.push(`panel:${typeof panel === "function" ? "toggle" : panel}`),
    openPalette: (mode) => calls.push(`palette:${mode}`),
    openMenu: () => calls.push("menu"),
    focusInspector: () => true,
    fit: () => calls.push("fit"),
    zoomBy: (factor) => calls.push(`zoom:${factor}`),
    actualSize: () => calls.push("actual"),
    download: () => calls.push("download"),
    snapshot: () => calls.push("snapshot"),
    addNote: () => calls.push("note"),
    addPart: (type) => {
      calls.push(`add:${type}`);
      return "new";
    },
    connect: (from, to) => calls.push(`connect:${from}:${to}`),
    cancelPlacing: () => false,
    connectPick: { get: () => pick, set: (value) => (pick = value) },
  };
  return { model, context, calls };
}

describe("command coverage (A11Y-22)", () => {
  it("has a handler or a written exemption for every command id", () => {
    const missing: string[] = [];
    for (const command of commands) {
      const handled =
        pageCommands.has(command.id) ||
        runBoardCommand(command.id, setup().context) ||
        runBoardCommand(command.id, setup(true).context);
      const exemption = commandExemptions[command.id];
      if (!handled && !exemption) missing.push(command.id);
      // An exemption is for a command that has no handler, and it says why.
      if (exemption) {
        expect(handled, `${command.id} has a handler and an exemption`).toBe(false);
        expect(exemption.length, command.id).toBeGreaterThan(20);
      }
    }
    expect(missing, "Commands with no handler and no exemption").toEqual([]);
  });

  it("names only registry commands in the exemptions and page commands", () => {
    const ids = new Set(commands.map((command) => command.id));
    for (const id of [...Object.keys(commandExemptions), ...pageCommands])
      expect(ids.has(id), id).toBe(true);
  });

  it("gives every command a title in the English catalog", () => {
    for (const command of commands)
      expect((en as Record<string, string>)[command.titleKey], command.titleKey).toBeTruthy();
  });
});

describe("board commands", () => {
  it("connects with C, an arrow and Enter, and opens quick add at a ghost", () => {
    const { model, context, calls } = setup();
    const cache = model.addPart("cache.redis", { x: 400, y: 320 }, "box-a");
    model.select(["api"]);
    expect(runBoardCommand("connect", context)).toBe(true);
    expect(model.tool.peek()).toBe("connect");
    // Postgres is already linked from the API, so the arrow skips it.
    runBoardCommand("selectRight", context);
    expect(context.connectPick.get()).toEqual({ from: "api", to: cache });
    runBoardCommand("rename", context);
    expect(calls.at(-1)).toBe(`connect:api:${cache}`);
    model.tool.value = "connect";
    model.select(["db"]);
    runBoardCommand("selectRight", context);
    expect(context.connectPick.get()).toEqual({ from: "db", ghost: "Right" });
    runBoardCommand("rename", context);
    expect(calls.at(-1)).toBe("palette:add");
  });

  it("keeps edits off a fixed board and opens quick add in game chrome", () => {
    const fixed = setup();
    fixed.context.fixedTopology = true;
    expect(runBoardCommand("delete", fixed.context)).toBe(false);
    expect(runBoardCommand("hotbar1", fixed.context)).toBe(false);
    const game = setup(true);
    runBoardCommand("add", game.context);
    expect(game.calls).toEqual(["palette:add"]);
    runBoardCommand("hotbar2", game.context);
    expect(game.calls.at(-1)).toBe("add:cache.redis");
  });

  it("clears one layer per Escape", () => {
    const { model, context } = setup();
    model.tool.value = "connect";
    context.connectPick.set({ from: "api", to: "db" });
    runBoardCommand("escape", context);
    expect(context.connectPick.get()).toBe(null);
    expect(model.tool.peek()).toBe("connect");
    runBoardCommand("escape", context);
    expect(model.tool.peek()).toBe("select");
    runBoardCommand("escape", context);
    expect(model.selection.peek().size).toBe(0);
  });
});
