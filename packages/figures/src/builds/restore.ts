import type { FigureBuild } from "../figure";
import { restoreFigure } from "../figures/restore";
import { num, span } from "../models/format";
import { RESTORE, restore } from "../models/restore";

const restoreBuild: FigureBuild = {
  build: restoreFigure,
  end: (locale) => {
    const model = restore(RESTORE.start, RESTORE.fast);
    return {
      interval: span(model.intervalS, locale),
      rpo: span(model.rpoS, locale),
      rto: span(model.rtoS, locale),
      rate: num(model.rate, locale),
    };
  },
};
export default restoreBuild;
