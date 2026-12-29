/**
 * Pure geometry for the Order list drag. The list is measured once when a drag
 * starts. While the card moves, nothing in the DOM changes order: other cards only get a
 * transform, and the order changes once, on drop.
 */

/** One card at rest, in list coordinates (px from the top of the list). */
export type Slot = { top: number; height: number };

const center = (slot: Slot) => slot.top + slot.height / 2;

/**
 * The index where the lifted card lands when it is moved `dy` px from its slot. A card makes
 * room when the lifted card covers its center: the bottom edge on the way down, the top edge
 * on the way up. The original slots stay the reference, so the result never oscillates.
 */
export function dropIndex(slots: readonly Slot[], from: number, dy: number): number {
  const lifted = slots[from];
  if (!lifted || !Number.isFinite(dy)) return from;
  const top = lifted.top + dy;
  const bottom = top + lifted.height;
  let index = from;
  for (let at = from + 1; at < slots.length; at++) {
    const slot = slots[at];
    if (!slot || bottom <= center(slot)) break;
    index = at;
  }
  if (index !== from) return index;
  for (let at = from - 1; at >= 0; at--) {
    const slot = slots[at];
    if (!slot || top >= center(slot)) break;
    index = at;
  }
  return index;
}

/** The space one card leaves in the list: its height and the gap after it. */
export function pitch(slots: readonly Slot[], from: number): number {
  const lifted = slots[from];
  if (!lifted) return 0;
  const next = slots[from + 1];
  const previous = slots[from - 1];
  const gap = next
    ? next.top - (lifted.top + lifted.height)
    : previous
      ? lifted.top - (previous.top + previous.height)
      : 0;
  return lifted.height + Math.max(0, gap);
}

/** How far the card at `index` moves aside while the lifted card hovers over `over`. */
export function shiftFor(slots: readonly Slot[], from: number, over: number, index: number) {
  if (index === from) return 0;
  const room = pitch(slots, from);
  if (from < over && index > from && index <= over) return -room;
  if (over < from && index >= over && index < from) return room;
  return 0;
}

/** The offset from its own slot at which the lifted card rests when it lands on `to`. */
export function restOffset(slots: readonly Slot[], from: number, to: number): number {
  const lifted = slots[from];
  const target = slots[to];
  if (!lifted || !target || from === to) return 0;
  if (to > from) return target.top + target.height - lifted.height - lifted.top;
  return target.top - lifted.top;
}

/** Keeps the lifted card near the list: a short pull past each end, never far away. */
export function clampOffset(slots: readonly Slot[], from: number, dy: number, slack = 24) {
  const lifted = slots[from];
  const first = slots[0];
  const last = slots[slots.length - 1];
  if (!lifted || !first || !last) return 0;
  const min = first.top - lifted.top - slack;
  const max = last.top + last.height - (lifted.top + lifted.height) + slack;
  return Math.min(max, Math.max(min, dy));
}

/** A copy of the list with one item moved. */
export function moveItem<T>(items: readonly T[], from: number, to: number): T[] {
  const next = [...items];
  if (from < 0 || from >= next.length || to < 0 || to >= next.length) return next;
  const [item] = next.splice(from, 1);
  if (item !== undefined) next.splice(to, 0, item);
  return next;
}

/** A copy of the list with two items swapped. */
export function swapItems<T>(items: readonly T[], a: T, b: T): T[] {
  const next = [...items];
  const ia = next.indexOf(a);
  const ib = next.indexOf(b);
  if (ia < 0 || ib < 0) return next;
  next[ia] = b;
  next[ib] = a;
  return next;
}

/**
 * Auto-scroll speed in px per frame when the pointer is near an edge of the visible part of
 * the scroll area: zero in the middle, up to `max` at the edge and past it.
 */
export function edgeSpeed(y: number, top: number, bottom: number, zone = 72, max = 18): number {
  if (!(bottom - top > zone * 2)) return 0;
  if (y < top + zone) return -max * Math.min(1, (top + zone - y) / zone) ** 2;
  if (y > bottom - zone) return max * Math.min(1, (y - (bottom - zone)) / zone) ** 2;
  return 0;
}
