import { isEditableTarget } from "@cogore/board";
import { type RefObject, useEffect } from "react";

interface PlayKeys {
  root: RefObject<HTMLElement | null>;
  submitButton: RefObject<HTMLButtonElement | null>;
  reportShown: boolean;
  showHint: boolean;
  dockOpen: boolean;
  blocked: boolean;
  submitOnEnter: boolean;
  hideHint(): void;
  hideSettings(): void;
}

/** Use each control's own action. Native typing and board commands keep their keys. */
export function usePlayKeys({
  root,
  submitButton,
  reportShown,
  showHint,
  dockOpen,
  blocked,
  submitOnEnter,
  hideHint,
  hideSettings,
}: PlayKeys) {
  useEffect(() => {
    const key = (event: KeyboardEvent) => {
      if (
        event.defaultPrevented ||
        event.repeat ||
        event.isComposing ||
        event.keyCode === 229 ||
        event.shiftKey ||
        event.altKey ||
        document.querySelector("dialog:modal, :popover-open")
      )
        return;
      const target = event.target;
      if (!(target instanceof HTMLElement)) return;
      // Placing the last part can disable the focused tile and move focus to the body.
      if (event.ctrlKey || event.metaKey) {
        if (
          event.key === "Enter" &&
          target === document.body &&
          !reportShown &&
          !blocked &&
          submitOnEnter
        ) {
          event.preventDefault();
          submitButton.current?.click();
        }
        return;
      }
      if (reportShown) {
        if (event.key === "Enter" && target.id === "play-report-title") {
          event.preventDefault();
          root.current?.querySelector<HTMLElement>(".report-actions .btn-primary")?.click();
        }
        return;
      }
      if (event.key === "Escape" && !isEditableTarget(target) && (dockOpen || showHint)) {
        event.preventDefault();
        if (showHint) {
          hideHint();
          root.current?.querySelector<HTMLButtonElement>(".play-hint-button")?.focus();
        } else {
          hideSettings();
          root.current?.querySelector<HTMLButtonElement>(".play-settings")?.focus();
        }
        return;
      }
      if (blocked || (target !== document.body && !root.current?.contains(target))) return;
      const field = target.matches(".pz-field input, .pz-option-input, .pz-scale");
      if (isEditableTarget(target) && !field) return;
      if (event.key === "Enter" && (field || target === document.body)) {
        if (submitOnEnter) {
          event.preventDefault();
          submitButton.current?.click();
        }
        return;
      }
      if (isEditableTarget(target) && !target.matches(".pz-option-input")) return;
      const digit = /^(?:Digit|Numpad)([1-9])$/.exec(event.code)?.[1];
      if (!digit || target.closest(".inspector, .play-menu, .game-panel, .board-surface")) return;
      const item = root.current?.querySelectorAll<HTMLElement>(
        ".pz-option-input, .order-label, .tray-part",
      )[Number(digit) - 1];
      if (!item || item.matches(":disabled")) return;
      event.preventDefault();
      item.click();
      if (item.matches(".pz-option-input")) item.focus();
      else if (item.matches(".tray-part")) submitButton.current?.focus();
      else item.scrollIntoView({ block: "nearest" });
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  });
}
