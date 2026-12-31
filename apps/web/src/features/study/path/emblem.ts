const hosts = "a, summary, article";

/** The emblem of the link or card around a node. A button in a card finds the emblem of the card. */
function emblemOf(node: EventTarget | null) {
  if (!(node instanceof Element)) return null;
  for (let host = node.closest(hosts); host; host = host.parentElement?.closest(hosts) ?? null) {
    const emblem = host.querySelector<SVGElement>(".path-emblem");
    if (emblem) return emblem;
  }
  return node.closest<SVGElement>(".path-emblem");
}

/** One full run. A pointer that leaves early does not cut the move. */
async function play(emblem: SVGElement) {
  if (emblem.hasAttribute("data-play")) return;
  emblem.setAttribute("data-play", "");
  const moves = emblem.getAnimations({ subtree: true });
  await Promise.allSettled(moves.map((move) => move.finished));
  emblem.removeAttribute("data-play");
}

export function startEmblems() {
  document.addEventListener("pointerover", (event) => {
    if (event.pointerType === "touch") return;
    const emblem = emblemOf(event.target);
    if (emblem && emblem !== emblemOf(event.relatedTarget)) void play(emblem);
  });
  document.addEventListener("focusin", (event) => {
    if (!(event.target instanceof Element && event.target.matches(":focus-visible"))) return;
    const emblem = emblemOf(event.target);
    if (emblem && emblem !== emblemOf(event.relatedTarget)) void play(emblem);
  });
  if (!matchMedia("(hover: none)").matches) return;
  const seen = new IntersectionObserver(
    (entries) => {
      for (const { isIntersecting, target } of entries) {
        if (!isIntersecting || !(target instanceof SVGElement)) continue;
        seen.unobserve(target);
        void play(target);
      }
    },
    { threshold: 1, rootMargin: "0px 0px -12% 0px" },
  );
  for (const emblem of document.querySelectorAll(".path-emblem")) seen.observe(emblem);
}
