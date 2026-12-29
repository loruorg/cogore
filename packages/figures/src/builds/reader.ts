import type { FigureBuild } from "../figure";
import { readerFigure } from "../figures/reader";
import { num } from "../models/format";
import { READER, reader } from "../models/reader";

const readerBuild: FigureBuild = {
  build: readerFigure,
  end: (locale, words) => {
    const model = reader(READER.start);
    return {
      mode: words[model.mode] ?? "",
      passed: num(model.passed, locale),
      total: num(READER.attacks, locale),
    };
  },
};
export default readerBuild;
