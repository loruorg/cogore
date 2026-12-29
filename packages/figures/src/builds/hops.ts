import type { FigureBuild } from "../figure";
import { hopsFigure } from "../figures/hops";
import { HOPS_DEFAULT, HOPS_SETS, type HopsSet } from "../models/hops";
import { setRef } from "../models/sets";

const hops: FigureBuild = {
  build: hopsFigure,
  end: (locale, words, input) => {
    const ref = setRef(input, HOPS_SETS, HOPS_DEFAULT);
    return (HOPS_SETS[ref.id] as HopsSet).values(ref.mode, locale, (name) => words[name] ?? "");
  },
};
export default hops;
