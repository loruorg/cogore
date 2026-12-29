export type CommandGroup = "tools" | "selection" | "edit" | "run" | "view" | "app";
export interface CommandDefinition {
  id: string;
  titleKey: string;
  group: CommandGroup;
  bindings: string[];
  synonyms: string[];
  repeat?: boolean;
  global?: boolean;
}

const definitions: Array<[CommandGroup, string, string[], string?, boolean?]> = [
  ["tools", "select", ["v"]],
  ["tools", "hand", ["h"], "pan"],
  ["tools", "connect", ["c"], "link join"],
  ["tools", "add", ["a", "/"], "part quick"],
  ["tools", "zone", ["r"], "region host"],
  ["tools", "note", ["n"]],
  ["tools", "cut", ["t"], "partition"],
  ...Array.from({ length: 9 }, (_, index): [CommandGroup, string, string[]] => [
    "tools",
    `hotbar${index + 1}`,
    [`${index + 1}`],
  ]),
  ["tools", "palette", ["0"]],
  ["tools", "escape", ["Escape"], "cancel close"],
  ...["Left", "Right", "Up", "Down"].flatMap(
    (direction): Array<[CommandGroup, string, string[], string?, boolean?]> => [
      ["selection", `select${direction}`, [`Arrow${direction}`]],
      ["selection", `extend${direction}`, [`Shift+Arrow${direction}`]],
      ["edit", `nudge${direction}`, [`Mod+Arrow${direction}`], "move", true],
      ["edit", `nudgeLarge${direction}`, [`Mod+Shift+Arrow${direction}`], "move", true],
    ],
  ),
  ["selection", "selectAll", ["Mod+a"]],
  ["edit", "rename", ["Enter", "F2"]],
  ["edit", "inspect", ["i"]],
  ["edit", "inspectFocus", ["Shift+i"]],
  ["edit", "delete", ["Delete", "Backspace"]],
  ["edit", "duplicate", ["Mod+d"]],
  ["edit", "wrap", ["Mod+g"]],
  ["edit", "unwrap", ["Mod+Shift+g"]],
  ["edit", "undo", ["Mod+z"]],
  ["edit", "redo", ["Mod+Shift+z", "Ctrl+y"]],
  ["run", "toggleRun", ["Space", "k"], "play pause"],
  ["run", "slower", ["j"]],
  ["run", "faster", ["l"]],
  ["run", "normalSpeed", ["Shift+k"]],
  ["run", "step", ["s"]],
  ["run", "stepTen", ["Shift+s"]],
  ["run", "break", ["x"], "fail kill chaos"],
  ["run", "heal", ["Shift+x"], "restore"],
  ["run", "submit", ["Mod+Enter"]],
  ["run", "scrubBack", ["["], "", true],
  ["run", "scrubAhead", ["]"], "", true],
  ["run", "scrubBackTen", ["Shift+["], "", true],
  ["run", "scrubAheadTen", ["Shift+]"], "", true],
  ["view", "frame", ["f"]],
  ["view", "fitAll", ["Shift+1"]],
  ["view", "fitSelection", ["Shift+2"]],
  ["view", "actualSize", ["Shift+0"]],
  ["view", "zoomIn", ["=", "+"], "", true],
  ["view", "zoomOut", ["-"], "", true],
  ["view", "lens", ["o"]],
  ["view", "lensOff", ["Shift+o"]],
  ["view", "blastRadius", ["b"]],
  ["view", "minimap", ["m"]],
  ["view", "grid", ["Shift+g"]],
  ["app", "commands", ["Mod+k"], "palette search"],
  ["app", "contextMenu", ["ContextMenu", "Shift+F10"], "menu actions"],
  ["app", "help", ["?", "Mod+/"]],
  ["app", "find", ["Mod+f"]],
  ["app", "snapshot", ["Mod+s"]],
  ["app", "export", ["Mod+Shift+e"]],
];

export const commands: readonly CommandDefinition[] = definitions.map(
  ([group, id, bindings, synonyms, repeat]) => ({
    group,
    id,
    bindings,
    titleKey: `command.${id}`,
    synonyms: synonyms?.split(" ") ?? [],
    repeat: repeat ?? false,
    global: ["commands", "help", "escape"].includes(id),
  }),
);

/** Prefix and word-start matches lead; recent commands break close results. */
export function searchCommands(
  query: string,
  recent: readonly string[] = [],
  labels: Readonly<Record<string, string>> = {},
): CommandDefinition[] {
  const needle = query.trim().toLocaleLowerCase();
  return commands
    .map((command) => {
      const title = (labels[command.titleKey] ?? command.id).toLocaleLowerCase();
      const haystack = `${title} ${command.synonyms.join(" ")}`;
      let score =
        needle === ""
          ? 1
          : title.startsWith(needle)
            ? 100
            : haystack.split(/\s+/).some((word) => word.startsWith(needle))
              ? 70
              : haystack.includes(needle)
                ? 50
                : 0;
      if (!score) {
        let cursor = 0;
        for (const letter of haystack) if (letter === needle[cursor]) cursor++;
        if (cursor === needle.length) score = 20;
      }
      const recency = recent.slice(0, 8).indexOf(command.id);
      return { command, score: score > 0 ? score + (recency < 0 ? 0 : 8 - recency) : 0 };
    })
    .filter((item) => item.score > 0)
    .sort((a, b) => b.score - a.score)
    .map((item) => item.command);
}
