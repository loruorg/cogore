import {
  type CSSProperties,
  type KeyboardEvent,
  type MouseEvent,
  type PointerEvent,
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { feedback } from "../../../lib/feedback";
import type { Translate } from "../../../lib/i18n";
import {
  clampOffset,
  dropIndex,
  edgeSpeed,
  moveItem,
  type Slot,
  shiftFor,
  swapItems,
} from "./drag";
import { Glyph } from "./Glyph";
import type { GlyphName } from "./glyphs";
import { LogAxis } from "./LogAxis";
import { EASE_OUT, offsetY, reducedMotion, SPRING, scrollParent, visibleBand } from "./motion";
import { formatTime, type LogDomain, logPosition } from "./scale";

/** What the checked answer shows on each card. */
export type OrderView = {
  /** `was` is the player's place, shown on a wrong card when the right order is on screen. */
  marks: ReadonlyMap<string, { right: boolean; was?: number }>;
  /** Seconds per step when the level gives one time per step. */
  times: ReadonlyMap<string, number> | null;
  domain: LogDomain | null;
  /** One worked line per step, when the level writes them. */
  notes: ReadonlyMap<string, string>;
};

type Session = {
  step: string;
  pointer: number;
  touch: boolean;
  handle: boolean;
  startX: number;
  startY: number;
  x: number;
  y: number;
  armed: boolean;
  timer: number;
  from: number;
  over: number;
  slots: Slot[];
  /** The visual offset of the lifted card when the drag began (a card can be mid-glide). */
  base: number;
  scroller: HTMLElement;
  startScroll: number;
  band: { top: number; bottom: number };
  frame: number;
  done: () => void;
};

const translate = (y: number) => `translate3d(0, ${y}px, 0)`;
const scrollTop = (element: HTMLElement) => element.scrollTop;

/**
 * The Order answer: cards on a numbered rail. Drag a card (a short press first on
 * touch, at once on its handle), tap two cards to swap them, or use the arrow buttons and
 * Alt+Arrow keys. During a drag only transforms change; the order changes once, on drop. Each
 * card then glides from where the eye last saw it.
 */
export function OrderBoard({
  shown,
  view,
  label,
  glyph,
  disabled,
  commit,
  announce,
  t,
}: {
  /** The order on screen: the player's order, or the right order after a failed check. */
  shown: readonly string[];
  view: OrderView | null;
  label: (step: string) => string;
  glyph: (step: string) => GlyphName;
  disabled: boolean;
  commit: (steps: string[]) => void;
  announce: (text: string) => void;
  t: Translate;
}) {
  const helpId = useId();
  const list = useRef<HTMLOListElement>(null);
  const cards = useRef(new Map<string, HTMLDivElement>());
  const session = useRef<Session | null>(null);
  /** Visual tops (viewport px) captured just before a change, for the glide after it. */
  const flip = useRef<Map<string, number> | null>(null);
  /** Rest tops (list px) after the last render, for changes that come from props. */
  const rest = useRef(new Map<string, number>());
  const focusAfter = useRef<{ step: string; control: "label" | "up" | "down" } | null>(null);
  const quietUntil = useRef(0);
  const [picked, setPicked] = useState<string | null>(null);
  const order = shown.join("\u0000");
  const latest = useRef({ shown, disabled, commit, announce, label, t });
  latest.current = { shown, disabled, commit, announce, label, t };

  const cardList = useCallback(
    () =>
      latest.current.shown.flatMap((step) => {
        const card = cards.current.get(step);
        return card ? [[step, card] as const] : [];
      }),
    [],
  );
  const visualTops = useCallback(
    () => new Map(cardList().map(([step, card]) => [step, card.getBoundingClientRect().top])),
    [cardList],
  );

  /**
   * Ends every drag style and lets each card glide from `before` (visual tops) to its rest
   * place. Called after the order changed (layout effect) or when a drag ends in place.
   */
  const settle = useCallback(
    (before: ReadonlyMap<string, number> | null, stagger = 0) => {
      const element = list.current;
      if (!element) return;
      element.removeAttribute("data-dragging");
      for (const station of element.querySelectorAll("[data-target]"))
        station.removeAttribute("data-target");
      const entries = cardList();
      for (const [, card] of entries) {
        for (const animation of card.getAnimations()) animation.cancel();
        card.style.transform = "";
        card.removeAttribute("data-lifted");
      }
      const top = element.getBoundingClientRect().top;
      const now = new Map(entries.map(([step, card]) => [step, card.getBoundingClientRect().top]));
      rest.current = new Map([...now].map(([step, value]) => [step, value - top]));
      if (!before || reducedMotion()) return;
      entries.forEach(([step, card], index) => {
        const from = before.get(step);
        const to = now.get(step);
        if (from === undefined || to === undefined || Math.abs(from - to) < 0.5) return;
        card.setAttribute("data-landing", "");
        const glide = card.animate([{ transform: translate(from - to) }, { transform: "none" }], {
          duration: stagger ? 620 : 420,
          delay: stagger * index,
          // The check result moves many cards far: a calm curve; a drop or a swap springs.
          easing: stagger ? EASE_OUT : SPRING,
          fill: "backwards",
        });
        glide.onfinish = glide.oncancel = () => card.removeAttribute("data-landing");
      });
    },
    [cardList],
  );

  // After every change of order: glide from the captured tops, else from the last rest
  // places (the check result reorders the cards from props). Then restore focus.
  // biome-ignore lint/correctness/useExhaustiveDependencies: The order string is the trigger.
  useLayoutEffect(() => {
    const element = list.current;
    if (!element) return;
    const before = flip.current;
    flip.current = null;
    if (before) settle(before);
    else if (rest.current.size > 0) {
      const top = element.getBoundingClientRect().top;
      settle(new Map([...rest.current].map(([step, value]) => [step, value + top])), 45);
    } else settle(null);
    const target = focusAfter.current;
    focusAfter.current = null;
    if (target) {
      const card = cards.current.get(target.step);
      const pick =
        target.control === "label"
          ? null
          : card?.querySelector<HTMLButtonElement>(
              `[data-move="${target.control}"]:not(:disabled)`,
            );
      (pick ?? card?.querySelector<HTMLButtonElement>(".pz-label"))?.focus({
        preventScroll: false,
      });
    }
  }, [order, settle]);

  /** Commits a new order and remembers where each card is now, for the glide. */
  const change = useCallback(
    (next: string[], focus?: { step: string; control: "label" | "up" | "down" }) => {
      flip.current = visualTops();
      focusAfter.current = focus ?? null;
      latest.current.commit(next);
      feedback("land");
      // The parent can refuse the change (busy): then the cards go back at once.
      const pending = flip.current;
      window.setTimeout(() => {
        if (flip.current === pending) {
          flip.current = null;
          settle(pending);
        }
      }, 400);
    },
    [visualTops, settle],
  );

  const move = (step: string, to: number, control: "label" | "up" | "down") => {
    const from = shown.indexOf(step);
    if (disabled || from < 0 || to < 0 || to >= shown.length || to === from) return;
    setPicked(null);
    change(moveItem(shown, from, to), { step, control });
    announce(t("play.orderMoved", { step: label(step), position: to + 1 }));
  };

  // ----- Drag -----
  const stop = useCallback(() => {
    const current = session.current;
    if (!current) return;
    session.current = null;
    window.clearTimeout(current.timer);
    cancelAnimationFrame(current.frame);
    current.done();
    const card = cards.current.get(current.step);
    try {
      if (card?.hasPointerCapture(current.pointer)) card.releasePointerCapture(current.pointer);
    } catch {}
  }, []);

  const place = useCallback(() => {
    const current = session.current;
    const element = list.current;
    if (!current?.armed || !element) return;
    const card = cards.current.get(current.step);
    if (!card) return;
    const scrolled = scrollTop(current.scroller) - current.startScroll;
    const dy = clampOffset(
      current.slots,
      current.from,
      current.base + (current.y - current.startY) + scrolled,
    );
    card.style.transform = translate(dy);
    const over = dropIndex(current.slots, current.from, dy);
    if (over === current.over) return;
    current.over = over;
    cardList().forEach(([, other], index) => {
      if (other === card) return;
      other.style.transform = translate(shiftFor(current.slots, current.from, over, index));
    });
    const stations = element.querySelectorAll(".pz-station");
    stations.forEach((station, index) => {
      if (index === over) station.setAttribute("data-target", "");
      else station.removeAttribute("data-target");
    });
  }, [cardList]);

  const tick = useCallback(() => {
    const current = session.current;
    if (!current?.armed) return;
    const speed = edgeSpeed(current.y, current.band.top, current.band.bottom);
    if (speed !== 0) {
      const scroller = current.scroller;
      const max = scroller.scrollHeight - scroller.clientHeight;
      scroller.scrollTop = Math.max(0, Math.min(max, scroller.scrollTop + speed));
    }
    place();
    current.frame = requestAnimationFrame(tick);
  }, [place]);

  const arm = useCallback(() => {
    const current = session.current;
    const element = list.current;
    if (!current || current.armed || !element || latest.current.disabled) return;
    window.clearTimeout(current.timer);
    const entries = cardList();
    const from = entries.findIndex(([step]) => step === current.step);
    const card = cards.current.get(current.step);
    if (from < 0 || !card) return;
    // Measure once. A card that still glides keeps its place on screen: the drag starts
    // from there, so nothing jumps.
    const top = element.getBoundingClientRect().top;
    const offsets = entries.map(([, item]) => offsetY(item));
    current.slots = entries.map(([, item], index) => ({
      top: item.getBoundingClientRect().top - top - (offsets[index] ?? 0),
      height: item.offsetHeight,
    }));
    entries.forEach(([, item], index) => {
      for (const animation of item.getAnimations()) animation.cancel();
      item.style.transform = translate(offsets[index] ?? 0);
      item.removeAttribute("data-landing");
    });
    current.base = offsets[from] ?? 0;
    current.from = from;
    current.over = -1;
    current.scroller = scrollParent(element);
    current.startScroll = scrollTop(current.scroller);
    current.band = visibleBand(current.scroller, element);
    current.armed = true;
    // Styles that start transitions go on after the frozen transforms.
    void element.offsetHeight;
    element.setAttribute("data-dragging", "");
    card.setAttribute("data-lifted", "");
    try {
      card.setPointerCapture(current.pointer);
    } catch {}
    setPicked(null);
    feedback("pick");
    place();
    current.frame = requestAnimationFrame(tick);
  }, [cardList, place, tick]);

  const drop = useCallback(
    (cancel: boolean) => {
      const current = session.current;
      if (!current) return;
      const { armed, from, over, step } = current;
      stop();
      if (!armed) return;
      quietUntil.current = performance.now() + 450;
      const to = cancel || over < 0 ? from : over;
      const steps = latest.current.shown;
      if (to === from) {
        settle(visualTops());
        return;
      }
      change(moveItem(steps, from, to));
      latest.current.announce(
        latest.current.t("play.orderMoved", { step: latest.current.label(step), position: to + 1 }),
      );
    },
    [stop, settle, visualTops, change],
  );

  const down = (event: PointerEvent<HTMLDivElement>, step: string) => {
    if (disabled || session.current) return;
    if (event.pointerType === "mouse" && event.button !== 0) return;
    const target = event.target as Element;
    if (target.closest(".pz-move")) return;
    const touch = event.pointerType !== "mouse";
    const handle = Boolean(target.closest(".pz-handle"));
    const onMove = (next: globalThis.PointerEvent) => {
      const current = session.current;
      if (!current || next.pointerId !== current.pointer) return;
      current.x = next.clientX;
      current.y = next.clientY;
      if (current.armed) {
        place();
        return;
      }
      const dx = current.x - current.startX;
      const dy = current.y - current.startY;
      if (!current.touch) {
        if (Math.hypot(dx, dy) >= 4) arm();
      } else if (current.handle) {
        if (Math.abs(dy) >= 4) arm();
      } else if (Math.hypot(dx, dy) > 10) stop();
    };
    const onUp = (next: globalThis.PointerEvent) => {
      if (next.pointerId === session.current?.pointer) drop(false);
    };
    const onCancel = (next: globalThis.PointerEvent) => {
      if (next.pointerId === session.current?.pointer) drop(true);
    };
    const onKey = (next: globalThis.KeyboardEvent) => {
      if (next.key === "Escape" && session.current?.armed) {
        next.preventDefault();
        drop(true);
      }
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    window.addEventListener("pointercancel", onCancel);
    window.addEventListener("keydown", onKey, true);
    session.current = {
      step,
      pointer: event.pointerId,
      touch,
      handle,
      startX: event.clientX,
      startY: event.clientY,
      x: event.clientX,
      y: event.clientY,
      armed: false,
      // Touch: a short press lifts the card (shorter on the handle); a swipe scrolls.
      timer: touch ? window.setTimeout(arm, handle ? 90 : 240) : 0,
      from: -1,
      over: -1,
      slots: [],
      base: 0,
      scroller: document.documentElement,
      startScroll: 0,
      band: { top: 0, bottom: 0 },
      frame: 0,
      done: () => {
        window.removeEventListener("pointermove", onMove);
        window.removeEventListener("pointerup", onUp);
        window.removeEventListener("pointercancel", onCancel);
        window.removeEventListener("keydown", onKey, true);
      },
    };
  };

  // A lifted card owns the touch: the page must not scroll under it. Touch events stay
  // passive until then, so scrolling elsewhere is never slowed.
  useEffect(() => {
    const element = list.current;
    if (!element) return;
    const block = (event: Event) => {
      if (session.current?.armed && event.cancelable) event.preventDefault();
    };
    const menu = (event: Event) => {
      if (session.current) event.preventDefault();
    };
    element.addEventListener("touchmove", block, { passive: false });
    element.addEventListener("contextmenu", menu);
    return () => {
      element.removeEventListener("touchmove", block);
      element.removeEventListener("contextmenu", menu);
    };
  }, []);
  // A busy check ends a drag in place; leaving the page ends it too.
  useEffect(() => {
    if (disabled && session.current) drop(true);
  }, [disabled, drop]);
  useEffect(() => () => stop(), [stop]);

  const tap = (event: MouseEvent<HTMLDivElement>, step: string) => {
    if ((event.target as Element).closest(".pz-move")) return;
    // Enter or Space on the label button sends a click with no pointer position.
    const keyboard = event.detail === 0;
    if (disabled || performance.now() < quietUntil.current) return;
    if (picked === null) {
      feedback("pick");
      setPicked(step);
      announce(t("play.orderSwapWith", { step: label(step) }));
    } else if (picked === step) setPicked(null);
    else {
      const other = picked;
      setPicked(null);
      // A keyboard swap keeps focus on the card; a tap does not draw a focus ring.
      change(swapItems(shown, other, step), keyboard ? { step, control: "label" } : undefined);
      announce(t("play.orderSwapped", { a: label(other), b: label(step) }));
    }
  };

  const key = (event: KeyboardEvent<HTMLDivElement>, step: string, index: number) => {
    if (event.key === "Escape" && picked) {
      setPicked(null);
      return;
    }
    if (!event.altKey || (event.key !== "ArrowUp" && event.key !== "ArrowDown")) return;
    event.preventDefault();
    move(step, event.key === "ArrowUp" ? index - 1 : index + 1, "label");
  };

  const domain = view?.domain ?? null;
  return (
    <section
      className="puzzle-answer order-answer pz-order"
      aria-label={t("play.orderAnswer")}
      data-checked={view ? "true" : undefined}
    >
      <p className="pz-help" id={helpId}>
        {picked ? t("play.order.picked", { step: label(picked) }) : t("play.puzzle.swap")}
      </p>
      {domain && view?.times && (
        <div className="pz-order-axis" aria-hidden="true">
          <LogAxis domain={domain} unit="s" />
        </div>
      )}
      <ol className="pz-order-list" ref={list}>
        {shown.map((step, index) => {
          const mark = view?.marks.get(step);
          const seconds = view?.times?.get(step);
          const note = view?.notes.get(step);
          return (
            <li key={step} className="pz-row" style={{ "--i": index } as CSSProperties}>
              <span className="pz-station tabular" aria-hidden="true">
                {index + 1}
              </span>
              {/* biome-ignore lint/a11y/noStaticElementInteractions: The card only widens the
                  hit area of its label button, which is the keyboard and screen reader control. */}
              <div
                className="pz-card"
                ref={(node) => {
                  if (node) cards.current.set(step, node);
                  else cards.current.delete(step);
                }}
                data-picked={picked === step || undefined}
                data-mark={mark ? (mark.right ? "right" : "wrong") : undefined}
                onPointerDown={(event) => down(event, step)}
                onClick={(event) => tap(event, step)}
                onKeyDown={(event) => key(event, step, index)}
              >
                <div className="pz-face">
                  {seconds !== undefined && domain && (
                    <span
                      className="pz-magnitude"
                      aria-hidden="true"
                      style={
                        {
                          "--at": logPosition(seconds, domain),
                          "--decades": Math.max(1, domain.hi - domain.lo),
                        } as CSSProperties
                      }
                    />
                  )}
                  <span className="pz-handle" aria-hidden="true">
                    <span className="pz-grip" />
                    <span className="pz-tile">
                      <Glyph name={glyph(step)} />
                      {mark && (
                        <span className="pz-badge">
                          <Glyph name={mark.right ? "pass" : "fail"} />
                        </span>
                      )}
                    </span>
                  </span>
                  <span className="pz-body">
                    <button
                      className="order-label pz-label"
                      type="button"
                      aria-pressed={picked === step}
                      aria-describedby={helpId}
                      disabled={disabled}
                    >
                      {label(step)}
                    </button>
                    {mark && (
                      <span className="sr-only">
                        {mark.right ? t("play.orderRight") : t("play.orderWrong")}
                      </span>
                    )}
                    {mark && !mark.right && mark.was !== undefined && (
                      <span className="pz-was tabular">
                        {t("play.orderPlace", { position: mark.was })}
                      </span>
                    )}
                    {seconds !== undefined && (
                      <span className="pz-value tabular">{formatTime(seconds)}</span>
                    )}
                    {note && <span className="pz-note">{note}</span>}
                  </span>
                  <span className="pz-moves">
                    <button
                      className="pz-move"
                      type="button"
                      data-move="up"
                      aria-label={t("play.moveUp", { step: label(step) })}
                      disabled={disabled || index === 0}
                      onClick={() => move(step, index - 1, "up")}
                    >
                      <svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true">
                        <path d="M6 15L12 9L18 15" />
                      </svg>
                    </button>
                    <button
                      className="pz-move"
                      type="button"
                      data-move="down"
                      aria-label={t("play.moveDown", { step: label(step) })}
                      disabled={disabled || index === shown.length - 1}
                      onClick={() => move(step, index + 1, "down")}
                    >
                      <svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true">
                        <path d="M6 9L12 15L18 9" />
                      </svg>
                    </button>
                  </span>
                </div>
              </div>
            </li>
          );
        })}
      </ol>
    </section>
  );
}
