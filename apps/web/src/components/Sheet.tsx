import { type ReactNode, useEffect, useEffectEvent, useId, useRef } from "react";
import { useMessages } from "../lib/i18n";
import { bindSheet, openSheet } from "./sheet-behavior";
import "../styles/sheet.css";

export interface SheetProps {
  /** The visible heading and the accessible name of the sheet. */
  title: string;
  /** Runs after the sheet closes: Close, Esc, a backdrop tap or a drag down. */
  onClose: () => void;
  /** Mount with `open` (the default) or keep it mounted and switch `open`. */
  open?: boolean;
  /** Extra class names for the `<dialog>`. */
  className?: string;
  children: ReactNode;
}

/**
 * The shared sheet. Phones: docked to the bottom edge, rounded top corners,
 * safe-area padding and a grab handle that a drag pulls down. Wider screens: centered.
 * It is a modal `<dialog>`: focus stays inside, Esc closes it, and focus returns to the
 * opener.
 */
export function Sheet({ title, onClose, open = true, className, children }: SheetProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  const { t } = useMessages();
  const closed = useEffectEvent(() => onClose());
  useEffect(() => {
    const node = dialog.current;
    if (!node || !open) return;
    openSheet(node);
    const unbind = bindSheet(node, closed);
    return () => {
      unbind();
      // The owner closed it (or unmounted it). Do not report this close back.
      if (node.open) node.close();
    };
  }, [open]);
  return (
    <dialog
      ref={dialog}
      className={className ? `sheet ${className}` : "sheet"}
      aria-labelledby={titleId}
    >
      <div className="sheet-grab" data-sheet-grab aria-hidden="true">
        <svg viewBox="0 0 40 6" focusable="false" aria-hidden="true">
          <path d="M3 3H37" />
        </svg>
      </div>
      <header className="sheet-head">
        <h2 id={titleId} className="sheet-title">
          {title}
        </h2>
        <button
          type="button"
          className="btn btn-text sheet-close"
          onClick={() => dialog.current?.close()}
        >
          {t("common.close")}
        </button>
      </header>
      <div className="sheet-body">{children}</div>
    </dialog>
  );
}
