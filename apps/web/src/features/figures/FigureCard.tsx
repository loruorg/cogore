import type { FigureKind } from "@cogore/figures";
import { useEffect, useRef, useState } from "react";
import type { FigureTexts } from "./card";
import "./figures.css";

// The drawing code runs on the server. A static import would put it into every island
// bundle; the client loads it only when a lazy slot needs a figure.
const server = import.meta.env.SSR ? await import("./build") : null;

const cache = new Map<string, string>();

/**
 * The client keeps the HTML the server built: it reads it from the page once, so islands
 * carry no drawing code and hydration never changes the drawing.
 */
function clientHtml(id: string): string {
  const known = cache.get(id);
  if (known !== undefined) return known;
  const html = document.querySelector(`[data-fx-slot="${id}"]`)?.innerHTML ?? "";
  if (html) cache.set(id, html);
  return html;
}

/**
 * An isometric figure card. The server draws it; the live code moves it when it is on screen.
 * `id` must be unique on the page. With `eager` off (a figure far below the fold), the page
 * carries an empty slot and the client draws the figure when the slot comes near the screen.
 */
export function FigureCard({
  kind,
  texts,
  id = kind,
  locale = "en",
  className,
  eager = true,
  data,
}: {
  kind: FigureKind;
  texts: FigureTexts;
  id?: string;
  locale?: string;
  className?: string;
  eager?: boolean;
  /** Data the figure draws from (a failed run). Give a new `id` when it changes. */
  data?: unknown;
}) {
  const slot = useRef<HTMLDivElement>(null);
  const [html, setHtml] = useState(() =>
    server ? (eager ? server.cardHtml(kind, texts, locale, "", data) : "") : clientHtml(id),
  );
  // A lazy slot draws its figure when it comes within 400 px of the screen.
  useEffect(() => {
    const node = slot.current;
    if (!node || html) return;
    let gone = false;
    const near = new IntersectionObserver(
      (entries) => {
        if (!entries.some((entry) => entry.isIntersecting)) return;
        near.disconnect();
        void import("./draw")
          .then((draw) => draw.drawCard(kind, texts, locale, data))
          .then((drawn) => {
            if (gone) return;
            cache.set(id, drawn);
            setHtml(drawn);
          })
          .catch(() => {
            // No figure: the text around the slot says the same.
          });
      },
      { rootMargin: "400px 0px" },
    );
    near.observe(node);
    return () => {
      gone = true;
      near.disconnect();
    };
  }, [html, id, kind, texts, locale, data]);
  useEffect(() => {
    const node = slot.current;
    if (!node || !html) return;
    let stop = () => {};
    let gone = false;
    void import("./boot").then(({ startFigure }) => {
      if (!gone) stop = startFigure(node);
    });
    return () => {
      gone = true;
      stop();
    };
  }, [html]);
  return (
    <div
      ref={slot}
      className={`fx-slot${html ? "" : " fx-pending"}${className ? ` ${className}` : ""}`}
      data-fx-slot={id}
      // biome-ignore lint/security/noDangerouslySetInnerHtml: the figure HTML is built from our own geometry and escaped text.
      dangerouslySetInnerHTML={{ __html: html }}
      suppressHydrationWarning
    />
  );
}
