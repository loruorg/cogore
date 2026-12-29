import { describe, expect, it } from "vitest";
import {
  bindingText,
  bindingValue,
  captureKey,
  conflictsOf,
  keyTokens,
  overridesFrom,
  platformBindings,
  savedFrom,
} from "./bindings";
import { type KeyInput, keyCommand } from "./router";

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

describe("stored bindings", () => {
  it("turns stored keys into router text and back", () => {
    const value = { key: "z", shift: true, alt: false, modKey: true };
    expect(bindingText(value)).toBe("Mod+Shift+z");
    expect(bindingValue("Mod+Shift+z")).toEqual(value);
    expect(bindingValue("Shift++")).toEqual({ key: "+", shift: true, alt: false, modKey: false });
    expect(bindingValue("Ctrl+y")).toBeNull();
  });

  it("drops unknown ids, fixed keys and Alt keys, and keeps a removed key", () => {
    expect(
      overridesFrom({
        undo: { key: "u", shift: false, alt: false, modKey: true },
        nope: { key: "q", shift: false, alt: false, modKey: false },
        escape: { key: "q", shift: false, alt: false, modKey: false },
        redo: { key: "r", shift: false, alt: true, modKey: false },
        add: { key: "", shift: false, alt: false, modKey: false },
      }),
    ).toEqual({ undo: ["Mod+u"], add: [] });
  });

  it("saves one portable key per command, or no key", () => {
    expect(savedFrom({ redo: ["Ctrl+y"], add: ["/"], escape: ["q"] })).toEqual({
      redo: { key: "", shift: false, alt: false, modKey: false },
      add: { key: "/", shift: false, alt: false, modKey: false },
    });
  });

  it("runs a rebound command and frees its old key", () => {
    const overrides = overridesFrom({ undo: { key: "e", shift: false, alt: false, modKey: true } });
    expect(keyCommand(key("e", "KeyE", { ctrlKey: true }), { mac: false, overrides })?.id).toBe(
      "undo",
    );
    expect(keyCommand(key("z", "KeyZ", { ctrlKey: true }), { mac: false, overrides })).toBeNull();
    expect(keyCommand(key("+", "Equal", { shiftKey: true }), { mac: false })?.id).toBe("zoomIn");
    expect(
      keyCommand(key("+", "Equal", { shiftKey: true }), {
        mac: false,
        overrides: { zoomIn: ["Shift++"] },
      })?.id,
    ).toBe("zoomIn");
  });
});

describe("key capture", () => {
  it("waits for the main key, cancels on Esc and refuses system keys", () => {
    expect(captureKey(key("Shift", "ShiftLeft", { shiftKey: true }), false)).toEqual({
      state: "wait",
    });
    expect(captureKey(key("Escape", "Escape"), false)).toEqual({ state: "cancel" });
    expect(captureKey(key("Tab", "Tab"), false)).toEqual({ state: "blocked", reason: "fixed" });
    expect(captureKey(key("w", "KeyW", { ctrlKey: true }), false)).toEqual({
      state: "blocked",
      reason: "reserved",
    });
    expect(captureKey(key("a", "KeyA", { altKey: true }), true)).toEqual({
      state: "blocked",
      reason: "reserved",
    });
    expect(captureKey(key("U", "KeyU", { metaKey: true, shiftKey: true }), true)).toEqual({
      state: "key",
      binding: "Mod+Shift+u",
    });
    expect(captureKey(key("&", "Digit1", { shiftKey: false }), false)).toEqual({
      state: "key",
      binding: "1",
    });
  });
});

describe("conflicts and display", () => {
  it("finds the commands that use a key, with Ctrl as Mod outside macOS", () => {
    expect(conflictsOf("select", "a")).toEqual(["add"]);
    expect(conflictsOf("undo", "Mod+y", {}, false)).toEqual(["redo"]);
    expect(conflictsOf("undo", "Mod+y", {}, true)).toEqual([]);
    expect(conflictsOf("select", "a", { add: ["/"] })).toEqual([]);
  });

  it("shows Cmd glyph words on macOS and Ctrl elsewhere", () => {
    expect(keyTokens("Mod+Shift+z", true)).toEqual([
      { word: "cmd" },
      { word: "shift" },
      { text: "Z" },
    ]);
    expect(keyTokens("Mod+Enter", false)).toEqual([{ word: "ctrl" }, { word: "enter" }]);
    expect(platformBindings(["Mod+Shift+z", "Ctrl+y"], true)).toEqual(["Mod+Shift+z"]);
  });

  it("shows the layout character where the layout types no Latin letters", () => {
    const russian = new Map([
      ["KeyZ", "я"],
      ["KeyA", "ф"],
    ]);
    expect(keyTokens("Mod+z", false, russian)).toEqual([{ word: "ctrl" }, { text: "Я" }]);
    const french = new Map([
      ["KeyW", "z"],
      ["KeyZ", "w"],
    ]);
    expect(keyTokens("Mod+z", false, french)).toEqual([{ word: "ctrl" }, { text: "Z" }]);
  });
});
