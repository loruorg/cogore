import { type CommandDefinition, commands } from "./registry";

// The package index exports this file only. Rebinding helpers live beside it.
export * from "./bindings";

export type KeyInput = Pick<
  KeyboardEvent,
  | "key"
  | "code"
  | "ctrlKey"
  | "metaKey"
  | "altKey"
  | "shiftKey"
  | "repeat"
  | "isComposing"
  | "keyCode"
>;
export interface KeyContext {
  mac: boolean;
  editable?: boolean;
  modal?: boolean;
  globalOnly?: boolean;
  overrides?: Readonly<Record<string, readonly string[]>>;
}

export function normalizedKey(event: KeyInput): string {
  if (/^(Digit|Numpad)[0-9]$/.test(event.code)) return event.code.slice(-1);
  if (event.key === " ") return "Space";
  if (/^[a-z]$/i.test(event.key)) return event.key.toLowerCase();
  if (/^Key[A-Z]$/.test(event.code) && event.key.length === 1 && !/[\x20-\x7e]/.test(event.key))
    return event.code.slice(-1).toLowerCase();
  return event.key;
}

export function reserved(event: KeyInput, mac: boolean): boolean {
  const key = normalizedKey(event),
    mod = mac ? event.metaKey : event.ctrlKey;
  if (event.ctrlKey && event.altKey) return true;
  if (mac && event.ctrlKey && (key.startsWith("Arrow") || key === "Space")) return true;
  if (event.altKey && (key === "ArrowLeft" || key === "ArrowRight" || !mac)) return true;
  if (["F1", "F3", "F5", "F6", "F7", "F11", "F12"].includes(key)) return true;
  if (
    mod &&
    (["t", "n", "w", "q", "Tab", "PageUp", "PageDown"].includes(key) || /^[1-9]$/.test(key))
  )
    return true;
  if (mod && !event.shiftKey && ["l", "r", "p", "o", "j", "u", "h", "m", ","].includes(key))
    return true;
  if (mod && !event.shiftKey && key === "y" && mac) return true;
  return mod && event.shiftKey && ["i", "j", "c", "p", "b", "Delete"].includes(key);
}

function matches(binding: string, event: KeyInput, mac: boolean): boolean {
  const parts = binding.split("+");
  // "+" alone and "Shift++" end with the plus key itself.
  const key = binding === "+" || binding.endsWith("++") ? "+" : parts.at(-1);
  const mod = parts.includes("Mod"),
    ctrl = parts.includes("Ctrl"),
    shift = parts.includes("Shift");
  // Shift produces + and ? on many layouts. Those aliases match the output character.
  const characterShift = key === "+" || key === "?";
  return (
    normalizedKey(event) === key &&
    event.metaKey === (mod && mac) &&
    event.ctrlKey === (ctrl || (mod && !mac)) &&
    !event.altKey &&
    (characterShift || event.shiftKey === shift) &&
    !(ctrl && mac)
  );
}

export function keyCommand(event: KeyInput, context: KeyContext): CommandDefinition | null {
  if (event.isComposing || event.keyCode === 229 || reserved(event, context.mac)) return null;
  for (const command of commands) {
    if ((context.editable || context.modal || context.globalOnly) && !command.global) continue;
    if (event.repeat && !command.repeat) continue;
    const bindings = context.overrides?.[command.id] ?? command.bindings;
    if (bindings.some((binding) => matches(binding, event, context.mac))) return command;
  }
  return null;
}

export function bindingConflicts(
  overrides: Readonly<Record<string, readonly string[]>>,
): Array<{ binding: string; commands: string[] }> {
  const bindings = new Map<string, string[]>();
  for (const command of commands)
    for (const binding of overrides[command.id] ?? command.bindings) {
      const used = bindings.get(binding) ?? [];
      used.push(command.id);
      bindings.set(binding, used);
    }
  return [...bindings]
    .filter(([, ids]) => ids.length > 1)
    .map(([binding, ids]) => ({ binding, commands: ids }));
}

export function isEditableTarget(target: EventTarget | null): boolean {
  return (
    target instanceof Element &&
    Boolean(
      target.closest("input, textarea, select, [contenteditable]:not([contenteditable='false'])"),
    )
  );
}
