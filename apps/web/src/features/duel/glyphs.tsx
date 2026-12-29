import { useEffect, useState } from "react";
import type { Outcome } from "./data";

/** Footprints-style glyphs (24-unit grid, 1.75 stroke). A state color never shows alone. */
const outcomePaths: Record<Outcome, string> = {
  won: "M5 12L10 17L19 8",
  lost: "M7 7L17 17M17 7L7 17",
  draw: "M6 10H18M6 14H18",
  cancelled: "M5 12H19",
  pending: "M12 5V12L16 14",
};

export function OutcomeGlyph({ outcome }: { outcome: Outcome }) {
  return (
    <svg
      className="duel-glyph"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.75"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {outcome === "pending" && <circle cx="12" cy="12" r="8" />}
      <path d={outcomePaths[outcome]} />
    </svg>
  );
}

/** A recorded run: a soft outline with two eyes. */
export function GhostGlyph() {
  return (
    <svg
      className="duel-glyph"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.75"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M5 20V11A7 7 0 0 1 19 11V20L16.5 18L14 20L12 18L10 20L7.5 18Z" />
      <path d="M9.5 11V11.1M14.5 11V11.1" />
    </svg>
  );
}

/** False while the tab is hidden, so loops can pause. */
export function usePageVisible(): boolean {
  const [visible, setVisible] = useState(true);
  useEffect(() => {
    const update = () => setVisible(document.visibilityState !== "hidden");
    update();
    document.addEventListener("visibilitychange", update);
    return () => document.removeEventListener("visibilitychange", update);
  }, []);
  return visible;
}
