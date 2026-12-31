import { reducedMotion } from "../../../state/motion";

const turn = { duration: 170, easing: "ease-in" } as const;
const land = { duration: 260, easing: "cubic-bezier(0.16, 1, 0.3, 1)" } as const;

/** Cards after the present one, around the end. */
const behind = (card: number, top: number, count: number) => (card - top + count) % count;

/**
 * The cards as one stack. A tap turns the top card over, the key under it moves on, and a swipe
 * does the same. The list in the page stays the list: this file only says who is on top.
 */
export function startCards(list: HTMLElement, bar: HTMLElement): void {
  const rows = [...list.children].filter((row): row is HTMLElement => row instanceof HTMLElement);
  const cards = rows.map((row) => row.querySelector("details"));
  const marks = [...bar.querySelectorAll<HTMLElement>(".place > span")];
  const count = rows.length;
  if (count < 2) return;
  let top = 0;
  let busy = false;

  const place = () => {
    rows.forEach((row, index) => {
      const depth = behind(index, top, count);
      row.style.setProperty("--depth", String(Math.min(depth, 3)));
      row.toggleAttribute("data-far", depth > 2);
      row.inert = depth > 0;
    });
    marks.forEach((mark, index) => {
      mark.toggleAttribute("data-lit", index <= top);
    });
  };

  // The text changes while the card stands on its edge, so one element makes the whole turn.
  const flip = async (card: HTMLDetailsElement) => {
    if (busy) return;
    if (reducedMotion.value) {
      card.open = !card.open;
      return;
    }
    busy = true;
    const side = card.open ? -1 : 1;
    try {
      await card.animate({ transform: ["none", `rotateY(${side * 90}deg)`] }, turn).finished;
      card.open = !card.open;
      await card.animate({ transform: [`rotateY(${side * -90}deg)`, "none"] }, land).finished;
    } finally {
      busy = false;
    }
  };

  const move = async (from = 0) => {
    const row = rows[top];
    const card = cards[top];
    if (busy || !row) return;
    if (!reducedMotion.value) {
      busy = true;
      list.dataset.moving = "";
      const away = from > 0 ? 1 : -1;
      const start = `translateX(${from}px) rotate(${from / 60}deg)`;
      const gone = `translateX(${away * 28}%) rotate(${away * 5}deg)`;
      await row
        .animate(
          { transform: [start, gone], opacity: [1, 0] },
          { duration: 200, easing: "ease-out" },
        )
        .finished.catch(() => {});
      delete list.dataset.moving;
      busy = false;
    }
    if (card) card.open = false;
    const before = rows.map((item) => getComputedStyle(item).transform);
    const held = document.activeElement === document.body || row.contains(document.activeElement);
    top = (top + 1) % count;
    place();
    if (held) cards[top]?.querySelector("summary")?.focus({ preventScroll: true });
    if (reducedMotion.value) return;
    rows.forEach((item, index) => {
      if (item !== row && !item.hasAttribute("data-far"))
        item.animate(
          { transform: [before[index] ?? "none", getComputedStyle(item).transform] },
          land,
        );
    });
  };

  list.addEventListener("click", (event) => {
    const summary = event.target instanceof Element ? event.target.closest("summary") : null;
    const card = summary?.closest("details");
    if (!card) return;
    event.preventDefault();
    void flip(card);
  });
  bar.querySelector("button")?.addEventListener("click", () => void move());
  list.addEventListener("keydown", (event) => {
    if (event.key !== "ArrowRight") return;
    event.preventDefault();
    void move();
  });
  swipe(
    list,
    () => (busy ? undefined : rows[top]),
    (shift) => void move(shift),
  );

  list.dataset.live = "";
  bar.hidden = false;
  place();
}

/** A finger takes the top card with it. Far enough and it leaves, else it goes back. */
function swipe(list: HTMLElement, card: () => HTMLElement | undefined, leave: (x: number) => void) {
  let held: { row: HTMLElement; id: number; x: number; shift: number } | undefined;
  list.addEventListener("pointerdown", (event) => {
    const row = card();
    if (event.pointerType === "mouse" || !row) return;
    held = { row, id: event.pointerId, x: event.clientX, shift: 0 };
  });
  list.addEventListener("pointermove", (event) => {
    if (event.pointerId !== held?.id) return;
    held.shift = event.clientX - held.x;
    list.dataset.moving = "";
    held.row.style.transform = `translateX(${held.shift}px) rotate(${held.shift / 60}deg)`;
  });
  const drop = (event: PointerEvent) => {
    if (event.pointerId !== held?.id) return;
    const { row, shift } = held;
    held = undefined;
    row.style.transform = "";
    delete list.dataset.moving;
    if (event.type === "pointerup" && Math.abs(shift) > 70) {
      leave(shift);
    } else if (shift && !reducedMotion.value)
      row.animate({ transform: [`translateX(${shift}px) rotate(${shift / 60}deg)`, "none"] }, land);
  };
  list.addEventListener("pointerup", drop);
  list.addEventListener("pointercancel", drop);
}
