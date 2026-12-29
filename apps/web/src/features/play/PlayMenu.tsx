import { type ReactNode, useId, useRef } from "react";
import { Icon, type IconName } from "../../components/Icon";

export interface MenuItem {
  id: string;
  label: string;
  icon: IconName;
  run: () => void;
  disabled?: boolean;
  /** Show this item only in the phone layout (the wide layout has its own control). */
  narrowOnly?: boolean;
  /** The menu stays open after the item runs (a setting that steps through values). */
  keepOpen?: boolean;
}

/**
 * The overflow menu of the play top bar. A popover: a tap outside or Esc closes it, and
 * focus goes back to the More button.
 */
export function PlayMenu({ label, items }: { label: string; items: MenuItem[] }): ReactNode {
  const id = useId();
  const list = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  if (items.length === 0) return null;
  const close = () => {
    try {
      list.current?.hidePopover();
    } catch {
      // Already closed.
    }
  };
  return (
    <>
      <button
        ref={button}
        className="board-icon play-more"
        type="button"
        data-narrow-only={items.every((item) => item.narrowOnly) || undefined}
        popoverTarget={id}
        aria-label={label}
        aria-haspopup="menu"
        title={label}
      >
        <Icon name="more" />
      </button>
      <div
        ref={list}
        id={id}
        className="play-menu"
        popover="auto"
        role="menu"
        aria-label={label}
        onToggle={(event) => {
          const open = (event.nativeEvent as ToggleEvent).newState === "open";
          button.current?.setAttribute("aria-expanded", String(open));
          if (open)
            list.current?.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus();
        }}
        onKeyDown={(event) => {
          if (event.key === "Escape") {
            // The board must not also clear its selection on this key.
            event.preventDefault();
            event.stopPropagation();
            close();
            button.current?.focus();
            return;
          }
          if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
          event.preventDefault();
          const buttons = [
            ...(list.current?.querySelectorAll<HTMLButtonElement>("button:not(:disabled)") ?? []),
          ].filter((item) => item.offsetParent !== null);
          const at = buttons.indexOf(document.activeElement as HTMLButtonElement);
          const next =
            buttons[(at + (event.key === "ArrowDown" ? 1 : -1) + buttons.length) % buttons.length];
          next?.focus();
        }}
      >
        {items.map((item) => (
          <button
            key={item.id}
            type="button"
            role="menuitem"
            data-narrow-only={item.narrowOnly || undefined}
            disabled={item.disabled}
            onClick={() => {
              if (!item.keepOpen) {
                close();
                button.current?.focus();
              }
              item.run();
            }}
          >
            <Icon name={item.icon} />
            {item.label}
          </button>
        ))}
      </div>
    </>
  );
}
