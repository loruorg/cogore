/** The fade at each edge that has more (math.css), for a browser without scroll timelines. */
export function startScrollers(root: ParentNode): void {
  if (CSS.supports("animation-timeline: scroll()")) return;
  const watch = new ResizeObserver((entries) => {
    for (const { target } of entries) draw(target);
  });
  const draw = (target: Element) => {
    if (!(target instanceof HTMLElement)) return;
    const { scrollLeft, scrollWidth, clientWidth, style } = target;
    const fade = (more: number) => `${Math.min(48, Math.max(0, more))}px`;
    style.setProperty("--more-before", fade(scrollLeft));
    style.setProperty("--more-after", fade(scrollWidth - clientWidth - scrollLeft));
  };
  for (const box of root.querySelectorAll(".study-math, .study-table, pre")) {
    box.addEventListener("scroll", () => draw(box), { passive: true });
    watch.observe(box);
  }
}
