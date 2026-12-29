import { type CommandDefinition, commands } from "./registry";
import { type KeyInput, normalizedKey, reserved } from "./router";

/** One stored key for a command (the account and device settings shape). */
export interface KeyBinding {
  key: string;
  shift: boolean;
  alt: boolean;
  modKey: boolean;
}
/** Command id to the bindings that replace its defaults. An empty list means no key. */
export type KeyOverrides = Readonly<Record<string, readonly string[]>>;

// Built on first use: router.ts re-exports this module, so nothing runs at load time.
let index: Map<string, CommandDefinition> | undefined;
const byId = {
  get(id: string) {
    if (!index) index = new Map(commands.map((command) => [command.id, command]));
    return index.get(id);
  },
  has: (id: string) => byId.get(id) !== undefined,
};
/** Keys that stay fixed: Esc cancels and closes, Tab leaves the board. */
export const fixedCommands: ReadonlySet<string> = new Set(["escape"]);
const modifierKeys = new Set(["Shift", "Control", "Meta", "Alt", "AltGraph", "CapsLock", "OS"]);

export function commandById(id: string): CommandDefinition | undefined {
  return byId.get(id);
}

/** "Mod+Shift+z" from a stored binding. An empty key means no key. */
export function bindingText(binding: KeyBinding): string {
  if (!binding.key) return "";
  return [binding.modKey && "Mod", binding.alt && "Alt", binding.shift && "Shift", binding.key]
    .filter(Boolean)
    .join("+");
}

/** The stored shape of "Mod+Shift+z". Only Mod, Alt and Shift are portable modifiers. */
export function bindingValue(text: string): KeyBinding | null {
  if (text === "") return { key: "", shift: false, alt: false, modKey: false };
  const parts = text === "+" ? ["+"] : text.split("+");
  const key = text.endsWith("++") ? "+" : (parts.at(-1) ?? "");
  const modifiers = text.endsWith("++") ? parts.slice(0, -2) : parts.slice(0, -1);
  if (!key || modifiers.some((part) => !["Mod", "Alt", "Shift"].includes(part))) return null;
  return {
    key,
    shift: modifiers.includes("Shift"),
    alt: modifiers.includes("Alt"),
    modKey: modifiers.includes("Mod"),
  };
}

/** Saved settings to router overrides. Unknown ids, fixed commands and bad values are dropped. */
export function overridesFrom(saved: Readonly<Record<string, KeyBinding>> | undefined | null) {
  const overrides: Record<string, string[]> = {};
  for (const [id, binding] of Object.entries(saved ?? {})) {
    if (!byId.has(id) || fixedCommands.has(id) || typeof binding?.key !== "string") continue;
    if (binding.key.length > 32 || binding.alt) continue;
    const text = bindingText(binding);
    overrides[id] = text ? [text] : [];
  }
  return overrides;
}

/**
 * Router overrides to the saved settings shape: one key per command, the first one that
 * works on every system. A command with no such key is saved with no key.
 */
export function savedFrom(overrides: KeyOverrides): Record<string, KeyBinding> {
  const saved: Record<string, KeyBinding> = {};
  for (const [id, bindings] of Object.entries(overrides)) {
    if (!byId.has(id) || fixedCommands.has(id)) continue;
    saved[id] = bindings.map(bindingValue).find((value) => value?.key) ?? {
      key: "",
      shift: false,
      alt: false,
      modKey: false,
    };
  }
  return saved;
}

/** The keys that run a command now. */
export function bindingsOf(id: string, overrides: KeyOverrides = {}): readonly string[] {
  return overrides[id] ?? byId.get(id)?.bindings ?? [];
}

/** The bindings that can fire on this platform: `Ctrl+` aliases never fire on macOS. */
export function platformBindings(bindings: readonly string[], mac: boolean): string[] {
  return bindings.filter((binding) => !(mac && binding.startsWith("Ctrl+")));
}

/** Ctrl is Mod outside macOS, so "Ctrl+y" and "Mod+y" are the same key there. */
function comparable(binding: string, mac: boolean) {
  return (!mac && binding.startsWith("Ctrl+") ? `Mod+${binding.slice(5)}` : binding).toLowerCase();
}

/** The other commands that use this key on this platform. */
export function conflictsOf(
  id: string,
  binding: string,
  overrides: KeyOverrides = {},
  mac = false,
): string[] {
  const wanted = comparable(binding, mac);
  return commands
    .filter(
      (command) =>
        command.id !== id &&
        platformBindings(bindingsOf(command.id, overrides), mac).some(
          (other) => comparable(other, mac) === wanted,
        ),
    )
    .map((command) => command.id);
}

export type Capture =
  | { state: "wait" }
  | { state: "cancel" }
  | { state: "blocked"; reason: "reserved" | "fixed" }
  | { state: "key"; binding: string };

/**
 * Turns one key press into a binding for the rebinding field. Modifier presses wait for
 * the main key. Esc cancels. Browser and system keys, Tab and Alt combinations are refused.
 */
export function captureKey(event: KeyInput, mac: boolean): Capture {
  if (event.isComposing || event.keyCode === 229 || modifierKeys.has(event.key))
    return { state: "wait" };
  const mod = mac ? event.metaKey : event.ctrlKey;
  if (event.key === "Escape" && !mod && !event.shiftKey && !event.altKey)
    return { state: "cancel" };
  const key = normalizedKey(event);
  if (key === "Tab" || key === "Escape") return { state: "blocked", reason: "fixed" };
  if (
    reserved(event, mac) ||
    event.altKey ||
    (mac && event.ctrlKey) ||
    (!mac && event.metaKey) ||
    key === "Unidentified" ||
    key === "Dead"
  )
    return { state: "blocked", reason: "reserved" };
  const text = bindingText({ key, shift: event.shiftKey, alt: false, modKey: mod });
  return { state: "key", binding: text };
}

/** Platform words a display can translate. Letters show in capitals. */
export type KeyToken =
  | { word: "ctrl" | "shift" | "alt" | "cmd" | "option" | "control" }
  | { word: "space" | "enter" | "escape" | "delete" | "backspace" | "tab" }
  | { word: "left" | "right" | "up" | "down" | "contextMenu" }
  | { text: string };

const keyWords: Record<string, KeyToken> = {
  Space: { word: "space" },
  Enter: { word: "enter" },
  Escape: { word: "escape" },
  Delete: { word: "delete" },
  Backspace: { word: "backspace" },
  Tab: { word: "tab" },
  ArrowLeft: { word: "left" },
  ArrowRight: { word: "right" },
  ArrowUp: { word: "up" },
  ArrowDown: { word: "down" },
  ContextMenu: { word: "contextMenu" },
};

/**
 * The parts of a binding for display. `Mod` is Cmd on macOS and Ctrl elsewhere. With a
 * keyboard layout map (where the browser has one), a letter that the layout cannot type
 * shows the character on the physical key that the router falls back to.
 */
export function keyTokens(
  binding: string,
  mac: boolean,
  layout?: ReadonlyMap<string, string> | null,
): KeyToken[] {
  const value = bindingValue(binding) ?? {
    key: binding.split("+").at(-1) ?? binding,
    shift: binding.includes("Shift+"),
    alt: false,
    modKey: false,
  };
  const ctrl = binding.startsWith("Ctrl+");
  const tokens: KeyToken[] = [];
  if (ctrl) tokens.push({ word: mac ? "control" : "ctrl" });
  if (value.modKey) tokens.push({ word: mac ? "cmd" : "ctrl" });
  if (value.alt) tokens.push({ word: mac ? "option" : "alt" });
  if (value.shift) tokens.push({ word: "shift" });
  tokens.push(keyWords[value.key] ?? { text: keyText(value.key, layout) });
  return tokens;
}

function keyText(key: string, layout?: ReadonlyMap<string, string> | null) {
  if (/^[a-z]$/.test(key) && layout) {
    const typed = new Set(layout.values());
    if (!typed.has(key)) {
      const printed = layout.get(`Key${key.toUpperCase()}`);
      if (printed) return printed.toLocaleUpperCase();
    }
  }
  return key.length === 1 ? key.toLocaleUpperCase() : key;
}

/** macOS key glyphs. Other systems use words from the message catalog. */
export const macGlyphs: Readonly<Record<string, string>> = {
  cmd: "⌘",
  shift: "⇧",
  option: "⌥",
  control: "⌃",
};
