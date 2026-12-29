import type { FigureBuild } from "../figure";
import { indexFigure } from "../figures/lookup";
import { fill, num } from "../models/format";
import { INDEX, index } from "../models/lookup";

const indexBuild: FigureBuild = {
  build: indexFigure,
  end: (locale, words) => {
    const model = index(INDEX.start);
    return {
      mode: words[model.on ? "on" : "off"] ?? "",
      reads: fill(words[model.on ? "pages" : "rows"] ?? "", { n: num(model.reads, locale) }),
      writes: num(model.writes, locale),
    };
  },
};
export default indexBuild;
