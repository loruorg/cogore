import type { CauseStep } from "@cogore/schema";
import type { Translate } from "../../lib/i18n";
import { clock } from "../../lib/metrics";
import { FigureCard } from "./FigureCard";
import { figureTexts } from "./texts";

/**
 * The part that broke first, under the post-mortem list of a failed run. The card draws on
 * the device only when it comes near the screen, so the report text and its actions never
 * wait for it. The drawing code turns the step into a shape and a load (models/failed).
 */
export function ReportFigure({
  steps,
  tickSeconds,
  partType,
  t,
}: {
  steps: readonly CauseStep[];
  tickSeconds: number;
  /** The catalog type of a part on the board, for the shape of a store. */
  partType?: ((id: string) => string | null) | undefined;
  t: Translate;
}) {
  const first = [...steps].sort((a, b) => a.tick - b.tick)[0];
  if (!first) return null;
  const { partId, connectionId, metric, value, threshold } = first;
  const data = {
    step: { partId, connectionId, metric, value, threshold },
    partType: partId ? (partType?.(partId) ?? null) : null,
    at: clock(first.tick * tickSeconds),
  };
  const id = `report-${first.tick}-${metric}-${partId ?? connectionId ?? "system"}-${Math.round(value * 100)}`;
  return (
    <FigureCard
      key={id}
      kind="failed"
      id={id}
      texts={figureTexts("failed", t)}
      eager={false}
      data={data}
      className="report-figure"
    />
  );
}
