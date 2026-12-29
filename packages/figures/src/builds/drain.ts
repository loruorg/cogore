import type { FigureBuild } from "../figure";
import { drainFigure } from "../figures/drain";
import { DRAIN_DEFAULT, DRAIN_SETS, drainValues } from "../models/drain";
import { setRef } from "../models/sets";

const drain: FigureBuild = {
  build: drainFigure,
  end: (locale, words, input) => {
    const ref = setRef(input, DRAIN_SETS, DRAIN_DEFAULT);
    return drainValues(ref.id, ref.mode, locale, (name) => words[name] ?? "");
  },
};
export default drain;
