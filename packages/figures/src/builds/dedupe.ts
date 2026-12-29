import type { FigureBuild } from "../figure";
import { dedupeFigure } from "../figures/dedupe";
import { DEDUPE, dedupe } from "../models/dedupe";
import { num } from "../models/format";

const dedupeBuild: FigureBuild = {
  build: dedupeFigure,
  end: (locale) => {
    const end = dedupe(DEDUPE.start);
    return {
      deliveries: num(end.deliveries, locale),
      applied: num(end.applied, locale),
      doubled: num(end.doubled, locale),
    };
  },
};
export default dedupeBuild;
