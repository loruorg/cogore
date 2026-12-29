import type { Translate } from "../../lib/i18n";
import { FigureCard } from "../figures/FigureCard";
import { levelFigure } from "../figures/kinds";
import { briefTexts } from "../figures/texts";

/**
 * The figure in a level brief: the planet for Light levels; a chip, a node, a rack or a
 * datacenter floor for Metal levels; for other levels the concept figure of the first concept.
 * On Estimate, Choose and Order levels the card has no readout; the control keeps its input words.
 */
export function BriefFigure({
  world,
  span,
  type,
  concepts,
  t,
}: {
  world: string;
  span?: string | undefined;
  type: string;
  concepts?: readonly string[];
  t: Translate;
}) {
  const kind = levelFigure(world, span, concepts);
  if (!kind) return null;
  return <FigureCard kind={kind} texts={briefTexts(kind, type, t)} className="brief-figure" />;
}
