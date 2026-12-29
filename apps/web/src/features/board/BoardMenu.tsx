import { bindingsOf } from "@cogore/board";
import { type KeyboardEvent, useEffect, useLayoutEffect, useRef, useState } from "react";
import { useMessages } from "../../lib/i18n";
import { commandTitle } from "./KeyHelp";
import { KeyCombo } from "./Keys";
import { isMac, useKeyOverrides } from "./key-store";
import "./keys.css";

/**
 * The board context menu (right click, long press, the Menu key, Shift+F10). Its items are
 * registry commands, so each shows its key. Esc closes it and focus goes back to the board.
 */
export function BoardMenu({
  at,
  ids,
  label,
  pick,
  onClose,
}: {
  /** Screen position inside the board, in CSS pixels. */
  at: { x: number; y: number };
  ids: readonly string[];
  label: string;
  pick: (id: string) => void;
  onClose: () => void;
}) {
  const { t } = useMessages();
  const overrides = useKeyOverrides();
  const [mac] = useState(isMac);
  const menu = useRef<HTMLDivElement>(null);
  const [place, setPlace] = useState(at);
  useLayoutEffect(() => {
    const element = menu.current,
      parent = element?.offsetParent;
    if (!element || !(parent instanceof HTMLElement)) return;
    setPlace({
      x: Math.max(8, Math.min(at.x, parent.clientWidth - element.offsetWidth - 8)),
      y: Math.max(8, Math.min(at.y, parent.clientHeight - element.offsetHeight - 8)),
    });
  }, [at]);
  useEffect(() => {
    menu.current?.querySelector<HTMLElement>('[role="menuitem"]')?.focus();
    const outside = (event: PointerEvent) => {
      if (!(event.target instanceof Node && menu.current?.contains(event.target))) onClose();
    };
    document.addEventListener("pointerdown", outside, true);
    return () => document.removeEventListener("pointerdown", outside, true);
  }, [onClose]);
  const key = (event: KeyboardEvent<HTMLDivElement>) => {
    const items = [...(menu.current?.querySelectorAll<HTMLElement>('[role="menuitem"]') ?? [])];
    const index = items.indexOf(document.activeElement as HTMLElement);
    let next: number | undefined;
    if (event.key === "ArrowDown") next = (index + 1) % items.length;
    else if (event.key === "ArrowUp") next = (index - 1 + items.length) % items.length;
    else if (event.key === "Home") next = 0;
    else if (event.key === "End") next = items.length - 1;
    else if (event.key === "Escape" || event.key === "Tab") {
      event.preventDefault();
      event.stopPropagation();
      onClose();
      return;
    }
    if (next === undefined) return;
    event.preventDefault();
    event.stopPropagation();
    items[next]?.focus();
  };
  return (
    <div
      ref={menu}
      className="board-menu-pop"
      role="menu"
      aria-label={label}
      style={{ left: place.x, top: place.y }}
      onKeyDown={key}
    >
      {ids.map((id) => (
        <button
          key={id}
          type="button"
          role="menuitem"
          tabIndex={-1}
          className="board-menu-item"
          onClick={() => pick(id)}
        >
          <span>{commandTitle(id, t)}</span>
          <KeyCombo bindings={bindingsOf(id, overrides)} mac={mac} t={t} />
        </button>
      ))}
    </div>
  );
}
