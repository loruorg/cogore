/**
 * Shared sheet behavior for `<dialog class="sheet">`, used by `Sheet.tsx` and by the
 * site menu in `SiteHeader.astro`. The dialog is modal (`showModal`), so the page
 * behind it is inert and focus stays in the sheet. Esc closes it natively and the
 * browser returns focus to the opener.
 *
 * Every close goes through `dialog.close()`. `onClose` runs on each `close` event,
 * so the owner hears about Esc, the backdrop and a drag down the same way.
 */
const dragClose = 72;

const phone = () => matchMedia("(max-width: 639px)").matches;

function outside(dialog: HTMLDialogElement, event: MouseEvent): boolean {
  if (event.target !== dialog) return false;
  const box = dialog.getBoundingClientRect();
  return (
    event.clientX < box.left ||
    event.clientX > box.right ||
    event.clientY < box.top ||
    event.clientY > box.bottom
  );
}

export function bindSheet(dialog: HTMLDialogElement, onClose?: () => void): () => void {
  const stop = new AbortController();
  const { signal } = stop;
  dialog.addEventListener("close", () => onClose?.(), { signal });
  // A tap on the backdrop closes the sheet. The press must start there too, so a text
  // selection that ends outside does not close it.
  let pressedOutside = false;
  dialog.addEventListener(
    "pointerdown",
    (event) => {
      pressedOutside = outside(dialog, event);
    },
    { signal },
  );
  dialog.addEventListener(
    "click",
    (event) => {
      if (pressedOutside && outside(dialog, event)) dialog.close();
      pressedOutside = false;
    },
    { signal },
  );
  // On phones the sheet follows a drag down from its grab bar or header.
  let start: { y: number; time: number; pointer: number } | undefined;
  let offset = 0;
  const handle = (target: EventTarget | null) =>
    target instanceof Element &&
    target.closest("[data-sheet-grab], .sheet-head") !== null &&
    target.closest("button, a, input, select, textarea, [tabindex]") === null;
  dialog.addEventListener(
    "pointerdown",
    (event) => {
      if (!phone() || !event.isPrimary || !handle(event.target)) return;
      start = { y: event.clientY, time: event.timeStamp, pointer: event.pointerId };
      offset = 0;
      dialog.setPointerCapture(event.pointerId);
      dialog.dataset.dragging = "";
    },
    { signal },
  );
  dialog.addEventListener(
    "pointermove",
    (event) => {
      if (!start || event.pointerId !== start.pointer) return;
      const pull = event.clientY - start.y;
      // Down follows the finger. Up gives a little and stops, like a held edge.
      offset = Math.max(0, pull);
      dialog.style.translate = `0 ${pull < 0 ? -Math.sqrt(-pull) : pull}px`;
    },
    { signal },
  );
  const release = (event: PointerEvent) => {
    if (!start || event.pointerId !== start.pointer) return;
    const speed = offset / Math.max(1, event.timeStamp - start.time);
    start = undefined;
    delete dialog.dataset.dragging;
    if (event.type === "pointerup" && (offset > dragClose || (offset > 16 && speed > 0.6))) {
      // The sheet leaves down from where the finger let go (sheet.css exit transition).
      dialog.style.translate = "0 100%";
      dialog.close();
    } else dialog.style.translate = "";
  };
  dialog.addEventListener("pointerup", release, { signal });
  dialog.addEventListener("pointercancel", release, { signal });
  return () => stop.abort();
}

/**
 * Opens a sheet and remembers the opener, so focus returns even if the browser does not.
 * Pass the control that opened it: some browsers do not focus a button on click.
 */
export function openSheet(
  dialog: HTMLDialogElement,
  opener: Element | null = document.activeElement,
): void {
  if (dialog.open) return;
  // A drag that closed the sheet left it below the edge.
  dialog.style.translate = "";
  dialog.showModal();
  dialog.addEventListener(
    "close",
    () => {
      if (opener instanceof HTMLElement && opener.isConnected) opener.focus();
    },
    { once: true },
  );
}
