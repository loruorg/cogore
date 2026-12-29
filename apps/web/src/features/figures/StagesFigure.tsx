import type { StageInput } from "@cogore/figures/models/stages";
import type { Translate } from "../../lib/i18n";
import { FigureCard } from "./FigureCard";
import { figureTexts } from "./texts";

// The strip data comes from the stage boards on the server only; the client keeps the HTML.
const model = import.meta.env.SSR ? await import("@cogore/figures/models/stages") : null;

/**
 * The stage strip of a staged run (a challenge or a core boss): the given parts of each
 * stage on one board, growing stage by stage. It draws only given boards, never a solution.
 */
export function StagesFigure({
  id,
  levels,
  t,
  locale,
}: {
  id: string;
  levels: readonly StageInput[];
  t: Translate;
  locale: string;
}) {
  const data = model ? { data: model.stagesData(levels) } : undefined;
  return (
    <FigureCard
      kind="stages"
      id={`stages-${id}`}
      texts={figureTexts("stages", t)}
      locale={locale}
      className="stage-figure"
      data={data}
    />
  );
}
