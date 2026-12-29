import type { FigureBuild } from "../figure";
import { diskFigure } from "../figures/disk";
import { DISK, disk } from "../models/disk";
import { fill, num, span } from "../models/format";

const diskBuild: FigureBuild = {
  build: diskFigure,
  end: (locale, words) => {
    const model = disk(DISK.start, DISK.ship);
    return {
      rate: num(model.rate, locale),
      mode: words[model.ship ? "ship" : "keep"] ?? "",
      verdict: model.ship
        ? fill(words.holds ?? "", { mb: num(model.localMb, locale) })
        : fill(words.full ?? "", { time: span(model.fullSeconds, locale) }),
    };
  },
};
export default diskBuild;
