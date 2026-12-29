import type { FigureBuild } from "../figure";
import { hitpathFigure } from "../figures/hitpath";
import { HITPATH_DEFAULT, HITPATH_SETS, hitValues } from "../models/hitpath";
import { setRef } from "../models/sets";

const hitpath: FigureBuild = {
  build: hitpathFigure,
  end: (locale, words, input) => {
    const ref = setRef(input, HITPATH_SETS, HITPATH_DEFAULT);
    return hitValues(ref.id, ref.mode, locale, (name) => words[name] ?? "");
  },
};
export default hitpath;
