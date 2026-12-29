import type { FigureBuild } from "../figure";
import { linkFigure } from "../figures/link";
import { num } from "../models/format";
import { LINK, link } from "../models/link";

const linkBuild: FigureBuild = {
  build: linkFigure,
  end: (locale, words) => {
    const model = link(LINK.start, 0);
    return {
      rate: num(model.rate, locale),
      demand: num(model.demand, locale),
      capacity: num(model.capacity, locale),
      verdict: words[model.fits ? "fits" : "over"] ?? "",
    };
  },
};
export default linkBuild;
