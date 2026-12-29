import type { FigureKind } from "@cogore/figures";
import { startFigure } from "./boot";
import type { FigureTexts } from "./card";

/**
 * Lazy slots of an Astro page (a figure far below the fold): the page carries only the words;
 * the figure is drawn on the device when the slot comes within 400 px of the screen, then it
 * starts. With JavaScript off the slot stays empty, and the text around it is complete.
 */
export function startLazyFigures(scope: ParentNode = document): void {
  for (const slot of scope.querySelectorAll<HTMLElement>("[data-fx-lazy]")) {
    let texts: FigureTexts;
    try {
      texts = JSON.parse(slot.dataset.fxTexts ?? "") as FigureTexts;
    } catch {
      continue;
    }
    const kind = slot.dataset.fxLazy as FigureKind;
    const near = new IntersectionObserver(
      (entries) => {
        if (!entries.some((entry) => entry.isIntersecting)) return;
        near.disconnect();
        void import("./draw")
          .then((draw) => draw.drawCard(kind, texts, slot.dataset.fxLocale ?? "en"))
          .then((html) => {
            slot.innerHTML = html;
            slot.classList.remove("fx-pending");
            startFigure(slot);
          })
          .catch(() => {
            // No figure: the text around the slot says the same.
          });
      },
      { rootMargin: "400px 0px" },
    );
    near.observe(slot);
  }
}
