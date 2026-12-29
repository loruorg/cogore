import type { FigureBuild } from "../figure";
import { tailFigure } from "../figures/tail";
import { latency, num, percent } from "../models/format";
import { TAIL, tail } from "../models/tail";

const tailBuild: FigureBuild = {
  build: tailFigure,
  end: (locale) => {
    const model = tail(TAIL.start);
    return {
      calls: num(model.calls, locale),
      share: percent(model.slowPages, locale),
      slow: latency(model.slowMs, locale),
    };
  },
};
export default tailBuild;
