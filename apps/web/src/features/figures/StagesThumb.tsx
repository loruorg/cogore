import type { StageInput } from "@cogore/figures/models/stages";
import { useState } from "react";
import "./figures.css";

// Drawn on the server only; the client keeps the HTML it finds and loads no drawing code.
const server = import.meta.env.SSR ? await import("./thumb") : null;
const cache = new Map<string, string>();

function clientHtml(id: string): string {
  const known = cache.get(id);
  if (known !== undefined) return known;
  const html = document.querySelector(`[data-fx-thumb="${id}"]`)?.innerHTML ?? "";
  if (html) cache.set(id, html);
  return html;
}

/**
 * A static isometric thumbnail of a staged run for a list card: the given parts of the last
 * stage on a board. It has no motion and no control, and the card text says the same, so
 * screen readers skip it.
 */
export function StagesThumb({ id, levels }: { id: string; levels: readonly StageInput[] }) {
  const [html] = useState(() => (server ? server.stagesThumb(levels) : clientHtml(id)));
  if (!html) return null;
  if (!server) cache.set(id, html);
  return (
    <div
      className="fx challenge-thumb"
      data-fx-thumb={id}
      aria-hidden="true"
      // biome-ignore lint/security/noDangerouslySetInnerHtml: the thumbnail is built from our own geometry.
      dangerouslySetInnerHTML={{ __html: html }}
      suppressHydrationWarning
    />
  );
}
