/**
 * Where the learner is: the line beside the text fills with the scroll, part by part. Under the
 * header a style sheet does the same (lesson.css), and this file only helps a browser that has no
 * scroll timeline.
 */
export function share(from: number, to: number): number {
  if (to <= from) return from <= 0 ? 1 : 0;
  return Math.min(1, Math.max(0, -from / (to - from)));
}

export function startPlace(root: HTMLElement): void {
  const parts = [...root.querySelectorAll<HTMLAnchorElement>("[data-rail]")].flatMap((link) => {
    const row = link.closest("li");
    const head = document.getElementById(link.dataset.rail ?? "");
    return row && head ? [{ link, row, head }] : [];
  });
  const text = root.querySelector("article");
  const end = root.querySelector("[data-end]") ?? text;
  const bar = root.querySelector<HTMLElement>(".lesson-progress");
  if (!text || !end || !parts.length) return;
  const timeline = CSS.supports("(animation-timeline: view()) and (timeline-scope: --lesson)");

  const drawn = new Map<HTMLElement, string>();
  const set = (element: HTMLElement, name: string, value: number) => {
    const at = value.toFixed(3);
    if (drawn.get(element) === at) return;
    drawn.set(element, at);
    element.style.setProperty(name, at);
  };
  let current: HTMLAnchorElement | undefined;
  const draw = () => {
    if (bar && !timeline) {
      const box = text.getBoundingClientRect();
      set(bar, "--read", share(box.top, box.bottom - innerHeight));
    }
    // A part begins when its title is in the upper third, where the eyes are.
    const line = innerHeight / 3;
    const tops = [...parts.map(({ head }) => head), end].map(
      (element) => element.getBoundingClientRect().top - line,
    );
    let now: HTMLAnchorElement | undefined;
    parts.forEach(({ link, row }, index) => {
      const top = tops[index] ?? 0;
      set(row, "--at", share(top, tops[index + 1] ?? top));
      if (top <= 0) now = link;
    });
    if (now === current) return;
    current?.removeAttribute("aria-current");
    now?.setAttribute("aria-current", "true");
    current = now;
  };

  let waiting = false;
  const next = () => {
    if (waiting) return;
    waiting = true;
    requestAnimationFrame(() => {
      waiting = false;
      draw();
    });
  };
  addEventListener("scroll", next, { passive: true });
  // A step that opens or the next question moves every part below it.
  new ResizeObserver(next).observe(text);
  draw();
}
