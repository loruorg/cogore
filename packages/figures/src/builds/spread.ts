import type { FigureBuild } from "../figure";
import { spreadFigure } from "../figures/spread";
import { setRef } from "../models/sets";
import { SPREAD_DEFAULT, SPREAD_SETS, type SpreadSet } from "../models/spread";

const spread: FigureBuild = {
  build: spreadFigure,
  end: (locale, words, input) => {
    const ref = setRef(input, SPREAD_SETS, SPREAD_DEFAULT);
    const set = SPREAD_SETS[ref.id] as SpreadSet;
    return set.values(ref.mode, locale, (name) => words[name] ?? "");
  },
};
export default spread;
