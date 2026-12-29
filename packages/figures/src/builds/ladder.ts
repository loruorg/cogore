import type { FigureBuild } from "../figure";
import { type LadderStep, ladderFigure } from "../figures/ladder";

const ladder: FigureBuild = {
  build: (label, data) => ladderFigure(label, (data ?? []) as LadderStep[]),
  // The static frame names the slowest step: the end of the run.
  end: (_locale, _words, data) => {
    const last = ((data ?? []) as LadderStep[]).at(-1);
    return { step: last?.name ?? "", time: last?.time ?? "" };
  },
};
export default ladder;
