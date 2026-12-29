import {
  bindingsOf,
  captureKey,
  commands,
  conflictsOf,
  fixedCommands,
  type KeyBinding,
  type KeyOverrides,
  overridesFrom,
  savedFrom,
} from "@cogore/board";
import { type KeyboardEvent, useEffect, useId, useMemo, useRef, useState } from "react";
import { type MessageKey, useMessages } from "../../lib/i18n";
import { commandExemptions } from "../board/commands";
import { commandGroups, commandTitle, displayCommands, KeyHelp } from "../board/KeyHelp";
import { comboWords, KeyCombo } from "../board/Keys";
import { useLayoutMap, useMac } from "../board/key-store";

type Problem =
  | { id: string; kind: "reserved" | "fixed" }
  | { id: string; kind: "conflict"; binding: string; others: string[] };

/** Same key text on this platform: Ctrl is Mod outside macOS. */
const same = (a: string, b: string, mac: boolean) => {
  const plain = (value: string) =>
    (!mac && value.startsWith("Ctrl+") ? `Mod+${value.slice(5)}` : value).toLowerCase();
  return plain(a) === plain(b);
};

/**
 * Settings, Keyboard: change the key of a board command, see
 * conflicts, reset one key or all. The keys live in the device settings and, for a
 * signed-in player, in the account preferences.
 */
export function KeyboardSettings({
  saved,
  signedIn,
  disabled,
  save,
  announce,
}: {
  saved: Readonly<Record<string, KeyBinding>> | undefined;
  signedIn: boolean;
  disabled: boolean;
  /** Stores the new keys. False when the save failed (the page shows the error). */
  save: (keyBindings: Record<string, KeyBinding>) => Promise<boolean>;
  announce: (text: string) => void;
}) {
  const { t } = useMessages();
  const mac = useMac();
  const layout = useLayoutMap();
  const overrides = useMemo(() => overridesFrom(saved), [saved]);
  const [capturing, setCapturing] = useState<string | null>(null);
  const [problem, setProblem] = useState<Problem | null>(null);
  const [help, setHelp] = useState(false);
  const captureButton = useRef<HTMLButtonElement>(null);
  const changeButtons = useRef(new Map<string, HTMLButtonElement>());
  const helpId = useId();
  const editable = displayCommands.filter(
    (command) => !fixedCommands.has(command.id) && !(command.id in commandExemptions),
  );
  const changed = Object.keys(overrides).length;
  useEffect(() => {
    if (capturing) captureButton.current?.focus();
  }, [capturing]);
  useEffect(() => {
    const row = problem && changeButtons.current.get(problem.id)?.closest("details");
    if (row) row.open = true;
  }, [problem]);

  const keysText = (bindings: readonly string[]) =>
    comboWords(bindings, mac, layout, t) || t("keys.noKey");
  const store = async (next: KeyOverrides, id: string) => {
    setCapturing(null);
    setProblem(null);
    if (await save(savedFrom(next)))
      announce(
        t("settings.keyboard.saved", {
          command: commandTitle(id, t),
          keys: keysText(bindingsOf(id, next)),
        }),
      );
    requestAnimationFrame(() => changeButtons.current.get(id)?.focus());
  };
  const apply = (id: string, binding: string, others: readonly string[]) => {
    const next: Record<string, readonly string[]> = { ...overrides };
    const defaults = commands.find((command) => command.id === id)?.bindings ?? [];
    if (defaults.length === 1 && defaults[0] === binding) delete next[id];
    else next[id] = [binding];
    // The key leaves the other commands. A command keeps its other keys, if it has any.
    for (const other of others)
      next[other] = bindingsOf(other, overrides).filter((value) => !same(value, binding, mac));
    void store(next, id);
  };
  const capture = (id: string) => (event: KeyboardEvent<HTMLButtonElement>) => {
    if (event.key === "Tab") {
      setCapturing(null);
      return;
    }
    const result = captureKey(event.nativeEvent, mac);
    if (result.state === "wait") return;
    event.preventDefault();
    event.stopPropagation();
    if (result.state === "cancel") {
      setCapturing(null);
      requestAnimationFrame(() => changeButtons.current.get(id)?.focus());
      return;
    }
    if (result.state === "blocked") {
      setProblem({ id, kind: result.reason });
      return;
    }
    const others = conflictsOf(id, result.binding, overrides, mac);
    if (others.length > 0) {
      setCapturing(null);
      setProblem({ id, kind: "conflict", binding: result.binding, others });
      return;
    }
    apply(id, result.binding, []);
  };

  return (
    <section id="keyboard" className="settings-section" aria-labelledby="keyboard-title">
      <h2 id="keyboard-title">{t("settings.keyboard.title")}</h2>
      <p className="settings-lead">
        {t("settings.keyboard.lead")}{" "}
        {signedIn ? t("settings.keyboard.synced") : t("settings.keyboard.local")}
      </p>
      <div className="keyboard-actions">
        <button
          className="btn btn-text"
          type="button"
          aria-haspopup="dialog"
          onClick={() => setHelp(true)}
        >
          {t("settings.keyboard.help")}
        </button>
        {changed > 0 && (
          <button
            className="btn btn-text"
            type="button"
            disabled={disabled}
            onClick={() => {
              setCapturing(null);
              setProblem(null);
              void save({}).then((ok) => {
                if (ok) announce(t("settings.keyboard.resetDone"));
              });
            }}
          >
            {t("settings.keyboard.resetAll")}
          </button>
        )}
      </div>
      {commandGroups.map((group) => {
        const items = editable.filter((command) => command.group === group);
        const count = items.filter((command) => command.id in overrides).length;
        return (
          // Edit starts open. The player opens and closes the rest; a problem opens its group.
          <details className="keyboard-group" key={group} open={group === "edit" || undefined}>
            <summary>
              <span className="keyboard-group-name">{t(`keys.group.${group}` as MessageKey)}</span>
              {count > 0 && (
                <span className="keyboard-group-changed">
                  {t("settings.keyboard.changed", { count })}
                </span>
              )}
            </summary>
            <ul className="keyboard-rows">
              {items.map((command) => {
                const title = commandTitle(command.id, t);
                const active = capturing === command.id;
                const issue = problem?.id === command.id ? problem : null;
                return (
                  <li
                    className="keyboard-row"
                    key={command.id}
                    data-command={command.id}
                    data-changed={command.id in overrides || undefined}
                  >
                    <span className="keyboard-name" id={`${helpId}-${command.id}`}>
                      {title}
                    </span>
                    <span className="keyboard-keys">
                      {active ? (
                        <button
                          ref={captureButton}
                          type="button"
                          className="key-capture"
                          aria-describedby={`${helpId}-press`}
                          onKeyDown={capture(command.id)}
                          onBlur={() => setCapturing((old) => (old === command.id ? null : old))}
                        >
                          {t("settings.keyboard.press")}
                          <span className="sr-only" id={`${helpId}-press`}>
                            {t("settings.keyboard.pressHelp", { command: title })}
                          </span>
                        </button>
                      ) : (
                        <KeyCombo
                          bindings={bindingsOf(command.id, overrides)}
                          mac={mac}
                          layout={layout}
                          t={t}
                        />
                      )}
                    </span>
                    <span className="keyboard-buttons">
                      <button
                        ref={(element) => {
                          if (element) changeButtons.current.set(command.id, element);
                          else changeButtons.current.delete(command.id);
                        }}
                        className="btn btn-text"
                        type="button"
                        disabled={disabled}
                        aria-label={t("settings.keyboard.changeLabel", { command: title })}
                        onClick={() => {
                          setProblem(null);
                          setCapturing(command.id);
                        }}
                      >
                        {t("settings.keyboard.change")}
                      </button>
                      {command.id in overrides && (
                        <button
                          className="btn btn-text"
                          type="button"
                          disabled={disabled}
                          aria-label={t("settings.keyboard.resetLabel", { command: title })}
                          onClick={() => {
                            const next = { ...overrides };
                            delete next[command.id];
                            void store(next, command.id);
                          }}
                        >
                          {t("settings.keyboard.reset")}
                        </button>
                      )}
                    </span>
                    {issue && (
                      <div className="keyboard-problem" role="alert">
                        <p>
                          {issue.kind === "conflict"
                            ? t("settings.keyboard.conflict", {
                                keys: keysText([issue.binding]),
                                command: issue.others.map((id) => commandTitle(id, t)).join(", "),
                              })
                            : issue.kind === "fixed"
                              ? t("settings.keyboard.fixed")
                              : t("settings.keyboard.reserved")}
                        </p>
                        {issue.kind === "conflict" && (
                          <span className="keyboard-buttons">
                            <button
                              className="btn btn-text"
                              type="button"
                              onClick={() => apply(command.id, issue.binding, issue.others)}
                            >
                              {t("settings.keyboard.useHere")}
                            </button>
                            <button
                              className="btn btn-text"
                              type="button"
                              onClick={() => {
                                setProblem(null);
                                changeButtons.current.get(command.id)?.focus();
                              }}
                            >
                              {t("settings.keyboard.cancel")}
                            </button>
                          </span>
                        )}
                      </div>
                    )}
                  </li>
                );
              })}
            </ul>
          </details>
        );
      })}
      {help && <KeyHelp onClose={() => setHelp(false)} />}
    </section>
  );
}
