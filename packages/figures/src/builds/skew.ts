import type { FigureBuild } from "../figure";
import { skewFigure } from "../figures/skew";
import { num } from "../models/format";
import { SKEW, skew } from "../models/skew";

const skewBuild: FigureBuild = {
  build: skewFigure,
  end: (locale, words) => {
    const model = skew(SKEW.start);
    return {
      mode: words[model.mode] ?? "",
      differ: num(model.differ, locale),
      total: num(model.features, locale),
    };
  },
};
export default skewBuild;
