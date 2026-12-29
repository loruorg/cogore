import { expect, it } from "vitest";
import { bindingConflicts, type KeyInput, keyCommand } from "./router";

function key(key: string, code: string, extra: Partial<KeyInput> = {}): KeyInput {
  return {
    key,
    code,
    ctrlKey: false,
    metaKey: false,
    altKey: false,
    shiftKey: false,
    repeat: false,
    isComposing: false,
    keyCode: 0,
    ...extra,
  };
}

it("uses layout letters with a physical fallback for non-Latin input", () => {
  expect(keyCommand(key("z", "KeyW", { metaKey: true }), { mac: true })?.id).toBe("undo");
  expect(keyCommand(key("я", "KeyZ", { ctrlKey: true }), { mac: false })?.id).toBe("undo");
  expect(keyCommand(key("&", "Digit1"), { mac: false })?.id).toBe("hotbar1");
});
it("leaves browser and OS shortcuts unchanged", () => {
  for (const letter of ["t", "w", "q", "n", "l", "r", "p", "o", "j", "u", "h", "m"]) {
    expect(
      keyCommand(key(letter, `Key${letter.toUpperCase()}`, { metaKey: true }), { mac: true }),
    ).toBeNull();
    expect(
      keyCommand(key(letter, `Key${letter.toUpperCase()}`, { ctrlKey: true }), { mac: false }),
    ).toBeNull();
  }
  expect(keyCommand(key("1", "Digit1", { metaKey: true }), { mac: true })).toBeNull();
  expect(keyCommand(key("ArrowLeft", "ArrowLeft", { ctrlKey: true }), { mac: true })).toBeNull();
  expect(keyCommand(key("a", "KeyA", { ctrlKey: true, altKey: true }), { mac: false })).toBeNull();
  expect(keyCommand(key("Tab", "Tab"), { mac: false })).toBeNull();
  expect(keyCommand(key("z", "KeyZ"), { mac: false })).toBeNull();
});
it("guards IME, text fields, modal focus and repeat events", () => {
  expect(keyCommand(key("k", "KeyK", { isComposing: true }), { mac: false })).toBeNull();
  expect(keyCommand(key("k", "KeyK", { keyCode: 229 }), { mac: false })).toBeNull();
  expect(keyCommand(key("k", "KeyK"), { mac: false, editable: true })).toBeNull();
  expect(keyCommand(key("k", "KeyK"), { mac: false, modal: true })).toBeNull();
  expect(keyCommand(key("k", "KeyK", { repeat: true }), { mac: false })).toBeNull();
  expect(
    keyCommand(key("ArrowRight", "ArrowRight", { ctrlKey: true, repeat: true }), { mac: false })
      ?.id,
  ).toBe("nudgeRight");
  expect(keyCommand(key("k", "KeyK", { metaKey: true }), { mac: true, editable: true })?.id).toBe(
    "commands",
  );
});
it("handles punctuation aliases, platform redo and custom binding conflicts", () => {
  expect(keyCommand(key("?", "Slash", { shiftKey: true }), { mac: false })?.id).toBe("help");
  expect(keyCommand(key("+", "Equal", { shiftKey: true }), { mac: false })?.id).toBe("zoomIn");
  expect(keyCommand(key("y", "KeyY", { ctrlKey: true }), { mac: false })?.id).toBe("redo");
  expect(bindingConflicts({ add: ["v"] })).toEqual([{ binding: "v", commands: ["select", "add"] }]);
});
