import type { FigureBuild } from "../figure";
import { failedFigure } from "../figures/failed";
import { failedWord, resolveFailed } from "../models/failed";
import { fill, percent } from "../models/format";

const failed: FigureBuild = {
  build: failedFigure,
  end: (locale, words, input) => {
    const data = resolveFailed(input);
    return {
      text: fill(words[failedWord(data)] ?? "", { load: percent(data.load, locale), at: data.at }),
    };
  },
};
export default failed;
