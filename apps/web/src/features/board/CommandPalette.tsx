import { bindingsOf, commandById, searchCommands } from "@cogore/board";
import { type KeyboardEvent, useEffect, useId, useMemo, useRef, useState } from "react";
import { Sheet } from "../../components/Sheet";
import { useMessages } from "../../lib/i18n";
import type { PaletteMode } from "./commands";
import { commandTitle } from "./KeyHelp";
import { KeyCombo } from "./Keys";
import { isMac, useKeyOverrides, useLayoutMap } from "./key-store";
import "./keys.css";

const RECENT = "cogore:recent-commands";

export function recentCommands(): string[] {
  try {
    const value = JSON.parse(localStorage.getItem(RECENT) ?? "[]");
    return Array.isArray(value) ? value.filter((id) => typeof id === "string").slice(0, 8) : [];
  } catch {
    return [];
  }
}
function remember(id: string) {
  try {
    localStorage.setItem(
      RECENT,
      JSON.stringify([id, ...recentCommands().filter((old) => old !== id)].slice(0, 8)),
    );
  } catch {
    // Storage can be off. The palette then has no recent list.
  }
}

/** Prefix and word-start matches lead; a letter-by-letter match is last. */
export function textScore(text: string, query: string): number {
  const needle = query.trim().toLocaleLowerCase(),
    haystack = text.toLocaleLowerCase();
  if (!needle) return 1;
  if (haystack.startsWith(needle)) return 100;
  if (haystack.split(/[\s.,-]+/).some((word) => word.startsWith(needle))) return 70;
  if (haystack.includes(needle)) return 50;
  let cursor = 0;
  for (const letter of haystack) if (letter === needle[cursor]) cursor++;
  return cursor === needle.length ? 20 : 0;
}

export interface PalettePart {
  type: string;
  title: string;
  help?: string | undefined;
  /** The tray key, 1 to 9. */
  key?: string | undefined;
}
export interface PaletteNode {
  id: string;
  title: string;
}
type Row =
  | { kind: "command"; id: string; title: string }
  | { kind: "part"; id: string; part: PalettePart }
  | { kind: "node"; id: string; node: PaletteNode };

/**
 * The command palette: commands, parts to add and parts on the board, from the
 * same registry as the keys. Mod+K opens all of it, A opens the parts, Mod+F the board.
 * Phones show it full screen.
 */
export function CommandPalette({
  mode,
  onClose,
  commandIds,
  parts,
  nodes,
  run,
}: {
  mode: PaletteMode;
  onClose: () => void;
  /** Commands that can run here now. */
  commandIds: readonly string[];
  parts: readonly PalettePart[];
  nodes: readonly PaletteNode[];
  run: (row: { kind: "command" | "part" | "node"; id: string }) => void;
}) {
  const { t } = useMessages();
  const overrides = useKeyOverrides();
  const layout = useLayoutMap();
  const [mac] = useState(isMac);
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const listId = useId();
  const chosen = useRef<Row | null>(null);
  const rows = useMemo((): Array<{ label: string; rows: Row[] }> => {
    const groups: Array<{ label: string; rows: Row[] }> = [];
    if (mode === "commands") {
      const allowed = new Set(commandIds);
      const labels = Object.fromEntries(
        commandIds.map((id) => [`command.${id}`, commandTitle(id, t)]),
      );
      const recent = recentCommands();
      const found = searchCommands(query, recent, labels).filter((command) =>
        allowed.has(command.id),
      );
      // With no query, the recent commands lead.
      if (!query.trim())
        found.sort(
          (a, b) =>
            (recent.includes(a.id) ? recent.indexOf(a.id) : 99) -
            (recent.includes(b.id) ? recent.indexOf(b.id) : 99),
        );
      groups.push({
        label: t("keys.palette.commands"),
        rows: found.map((command) => ({
          kind: "command",
          id: command.id,
          title: commandTitle(command.id, t),
        })),
      });
    }
    if (mode !== "find") {
      groups.push({
        label: t("keys.palette.parts"),
        rows: parts
          .map((part) => ({ part, score: textScore(`${part.title} ${part.type}`, query) }))
          .filter((item) => item.score > 0 && (mode === "add" || query.trim()))
          // Equal scores keep the tray order.
          .sort((a, b) => b.score - a.score)
          .map(({ part }) => ({ kind: "part", id: part.type, part })),
      });
    }
    if (mode !== "add") {
      groups.push({
        label: t("keys.palette.board"),
        rows: nodes
          .map((node) => ({ node, score: textScore(node.title, query) }))
          .filter((item) => item.score > 0 && (mode === "find" || query.trim()))
          .sort((a, b) => b.score - a.score)
          .map(({ node }) => ({ kind: "node", id: node.id, node })),
      });
    }
    // The group with the best match leads. On a tie, commands come first.
    const best = (group: { rows: Row[] }) =>
      Math.max(
        0,
        ...group.rows.map((row) =>
          textScore(
            row.kind === "command"
              ? `${row.title} ${commandById(row.id)?.synonyms.join(" ") ?? ""}`
              : row.kind === "part"
                ? `${row.part.title} ${row.part.type}`
                : row.node.title,
            query,
          ),
        ),
      );
    return groups
      .filter((group) => group.rows.length > 0)
      .map((group) => ({ group, score: best(group) }))
      .sort((a, b) => b.score - a.score)
      .map(({ group }) => group);
  }, [mode, query, commandIds, parts, nodes, t]);
  const flat = rows.flatMap((group) => group.rows);
  const current = flat[Math.min(active, flat.length - 1)];
  const optionId = (row: Row) => `${listId}-${row.kind}-${row.id}`;
  useEffect(() => {
    if (current) document.getElementById(optionId(current))?.scrollIntoView({ block: "nearest" });
  });
  const choose = (row: Row | undefined) => {
    if (!row) return;
    if (row.kind === "command") remember(row.id);
    chosen.current = row;
    onClose();
  };
  const runRef = useRef(run);
  runRef.current = run;
  // The sheet closes first, so focus is back on the board before the command runs.
  useEffect(
    () => () => {
      const row = chosen.current;
      if (row) requestAnimationFrame(() => runRef.current(row));
    },
    [],
  );
  const key = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.nativeEvent.isComposing) return;
    const last = flat.length - 1;
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const step = event.key === "ArrowDown" ? 1 : -1;
      setActive((old) => (last < 0 ? 0 : (Math.min(old, last) + step + last + 1) % (last + 1)));
    } else if (event.key === "Home" && event.ctrlKey) setActive(0);
    else if (event.key === "End" && event.ctrlKey) setActive(Math.max(0, last));
    else if (event.key === "Enter") {
      event.preventDefault();
      choose(current);
    }
  };
  const title =
    mode === "add"
      ? t("keys.palette.addTitle")
      : mode === "find"
        ? t("keys.palette.findTitle")
        : t("keys.palette.title");
  return (
    <Sheet title={title} onClose={onClose} className="palette">
      <input
        className="palette-input"
        ref={(element) => element?.setAttribute("autofocus", "")}
        type="text"
        role="combobox"
        aria-label={
          mode === "add"
            ? t("keys.palette.searchAdd")
            : mode === "find"
              ? t("keys.palette.searchFind")
              : t("keys.palette.search")
        }
        aria-expanded="true"
        aria-controls={listId}
        aria-autocomplete="list"
        aria-activedescendant={current ? optionId(current) : undefined}
        value={query}
        onChange={(event) => {
          setQuery(event.target.value);
          setActive(0);
        }}
        onKeyDown={key}
        autoCapitalize="none"
        autoCorrect="off"
        spellCheck={false}
        enterKeyHint="go"
      />
      <div className="palette-list" id={listId} role="listbox" aria-label={title}>
        {rows.map((group) => (
          // biome-ignore lint/a11y/useSemanticElements: An option group inside a listbox. A fieldset is for form fields.
          <div role="group" aria-label={group.label} key={group.label}>
            <div className="palette-group" aria-hidden="true">
              {group.label}
            </div>
            {group.rows.map((row) => (
              // biome-ignore lint/a11y/useKeyWithClickEvents: The search field moves the active option and Enter picks it.
              <div
                key={optionId(row)}
                id={optionId(row)}
                role="option"
                tabIndex={-1}
                aria-selected={row === current}
                className="palette-option"
                onPointerMove={() => setActive(flat.indexOf(row))}
                onClick={() => choose(row)}
              >
                <span className="palette-text">
                  <span className="palette-title">
                    {row.kind === "command"
                      ? row.title
                      : row.kind === "part"
                        ? row.part.title
                        : row.node.title}
                  </span>
                  {row.kind === "part" && row.part.help && (
                    <span className="palette-help">{row.part.help}</span>
                  )}
                </span>
                {row.kind === "command" && (
                  <KeyCombo
                    bindings={bindingsOf(row.id, overrides)}
                    mac={mac}
                    layout={layout}
                    t={t}
                  />
                )}
                {row.kind === "part" && row.part.key && (
                  <KeyCombo bindings={[row.part.key]} mac={mac} layout={layout} t={t} />
                )}
              </div>
            ))}
          </div>
        ))}
      </div>
      {flat.length === 0 && (
        <p className="palette-empty" role="status">
          {t("keys.palette.empty")}
        </p>
      )}
    </Sheet>
  );
}
