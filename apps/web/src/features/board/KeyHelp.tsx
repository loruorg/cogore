import { bindingsOf, type CommandGroup, commands, keyCommand } from "@cogore/board";
import { useEffect, useId, useMemo, useRef, useState } from "react";
import { Sheet } from "../../components/Sheet";
import { type MessageKey, type Translate, useMessages } from "../../lib/i18n";
import { commandExemptions } from "./commands";
import { comboWords, KeyCombo } from "./Keys";
import { isMac, useKeyOverrides, useLayoutMap } from "./key-store";
import "./keys.css";

export const commandGroups: readonly CommandGroup[] = [
  "tools",
  "selection",
  "edit",
  "run",
  "view",
  "app",
];
const gestures = ["tap", "drag", "pan", "pinch", "link", "hold", "tile"] as const;

export const commandTitle = (id: string, t: Translate) => t(`command.${id}` as MessageKey);

/** Commands for display: in each group, the arrow commands come after the others. */
export const displayCommands = [...commands].sort(
  (a, b) => Number(/(Left|Right|Up|Down)$/.test(a.id)) - Number(/(Left|Right|Up|Down)$/.test(b.id)),
);

/** True for a key that a field or a button uses itself. */
function nativeKey(event: KeyboardEvent) {
  const target = event.target;
  if (!(target instanceof Element)) return false;
  if (target.closest("input, textarea, select, [contenteditable]:not([contenteditable='false'])"))
    return !(event.metaKey || event.ctrlKey);
  return (
    target.closest("button, a, summary") !== null && (event.key === "Enter" || event.key === " ")
  );
}

/**
 * The keyboard help sheet: every command in groups, with search. While it
 * is open, a key press highlights the command of that key and does not run it.
 */
export function KeyHelp({
  onClose,
  later = (id) => id in commandExemptions,
}: {
  onClose: () => void;
  /** Commands that have no handler on this screen yet. They show "Not yet". */
  later?: (id: string) => boolean;
}) {
  const { t } = useMessages();
  const overrides = useKeyOverrides();
  const layout = useLayoutMap();
  const [mac] = useState(isMac);
  const [query, setQuery] = useState("");
  const [found, setFound] = useState<{ id: string | null; at: number } | null>(null);
  const [touch] = useState(
    () => typeof matchMedia === "function" && matchMedia("(any-pointer: coarse)").matches,
  );
  const rows = useRef(new Map<string, HTMLElement>());
  const searchId = useId();
  const rowsOf = useMemo(() => {
    const needle = query.trim().toLocaleLowerCase();
    return displayCommands.filter((command) => {
      if (!needle) return true;
      const title = commandTitle(command.id, t).toLocaleLowerCase();
      const keys = comboWords(bindingsOf(command.id, overrides), mac, layout, t)
        .toLocaleLowerCase()
        .split(/[\s+]+/);
      return (
        title.includes(needle) ||
        command.synonyms.some((word) => word.startsWith(needle)) ||
        keys.includes(needle)
      );
    });
  }, [query, t, overrides, mac, layout]);

  // Press-to-highlight: a key shows its command. The board behind the modal sheet does not
  // get the key, and the page does not either.
  useEffect(() => {
    const press = (event: KeyboardEvent) => {
      if (event.key === "Escape" || event.key === "Tab" || event.defaultPrevented) return;
      if (["Shift", "Control", "Meta", "Alt", "AltGraph", "CapsLock"].includes(event.key)) return;
      if (nativeKey(event)) return;
      const command = keyCommand(event, { mac, overrides });
      // A plain letter in no field and with no command still says that nothing uses it.
      if (!command && (event.metaKey || event.ctrlKey || event.altKey)) return;
      event.preventDefault();
      event.stopPropagation();
      setQuery("");
      setFound({ id: command?.id ?? null, at: event.timeStamp });
    };
    window.addEventListener("keydown", press, true);
    return () => window.removeEventListener("keydown", press, true);
  }, [mac, overrides]);
  useEffect(() => {
    if (found?.id) rows.current.get(found.id)?.scrollIntoView({ block: "nearest" });
  }, [found]);

  const foundTitle = found?.id ? commandTitle(found.id, t) : "";
  return (
    <Sheet title={t("keys.title")} onClose={onClose} className="key-help">
      <div className="key-help-search">
        <label className="key-help-label" htmlFor={searchId}>
          {t("keys.search")}
        </label>
        <input
          id={searchId}
          ref={(element) => {
            // The modal opens after this ref runs. A fine pointer starts in the search
            // field; a phone keeps the keyboard closed until the player taps it.
            if (element && !touch) element.setAttribute("autofocus", "");
          }}
          type="search"
          value={query}
          onChange={(event) => {
            setQuery(event.target.value);
            setFound(null);
          }}
          autoCapitalize="none"
          autoCorrect="off"
          spellCheck={false}
          enterKeyHint="search"
        />
        <p className="key-help-hint">{t("keys.pressHint")}</p>
        <p className="key-help-found" role="status">
          {found
            ? found.id
              ? t("keys.found", {
                  command: foundTitle,
                  keys:
                    comboWords(bindingsOf(found.id, overrides), mac, layout, t) || t("keys.noKey"),
                })
              : t("keys.notFound")
            : ""}
        </p>
      </div>
      <div className="key-help-list">
        {touch && !query && (
          <section className="key-group key-group-touch" aria-labelledby={`${searchId}-touch`}>
            <h3 id={`${searchId}-touch`}>{t("keys.touch.title")}</h3>
            <dl className="key-rows">
              {gestures.map((gesture) => (
                <div className="key-row" key={gesture}>
                  <dt>{t(`keys.touch.${gesture}` as MessageKey)}</dt>
                  <dd className="key-gesture">{t(`keys.touch.${gesture}Name` as MessageKey)}</dd>
                </div>
              ))}
            </dl>
          </section>
        )}
        {rowsOf.length === 0 && <p className="key-help-empty">{t("keys.noResults")}</p>}
        <div className="key-groups">
          {commandGroups.map((group) => {
            const items = rowsOf.filter((command) => command.group === group);
            if (items.length === 0) return null;
            return (
              <section className="key-group" key={group} aria-labelledby={`${searchId}-${group}`}>
                <h3 id={`${searchId}-${group}`}>{t(`keys.group.${group}` as MessageKey)}</h3>
                <dl className="key-rows">
                  {items.map((command) => (
                    <div
                      className="key-row"
                      key={command.id}
                      data-command={command.id}
                      data-found={found?.id === command.id || undefined}
                      aria-current={found?.id === command.id || undefined}
                      ref={(element) => {
                        if (element) rows.current.set(command.id, element);
                        else rows.current.delete(command.id);
                      }}
                    >
                      <dt>
                        {commandTitle(command.id, t)}
                        {later(command.id) && <span className="key-later">{t("keys.notYet")}</span>}
                      </dt>
                      <dd>
                        <KeyCombo
                          bindings={bindingsOf(command.id, overrides)}
                          mac={mac}
                          layout={layout}
                          t={t}
                        />
                      </dd>
                    </div>
                  ))}
                </dl>
              </section>
            );
          })}
        </div>
      </div>
    </Sheet>
  );
}
