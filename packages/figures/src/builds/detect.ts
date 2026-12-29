import type { FigureBuild } from "../figure";
import { detectFigure } from "../figures/detect";
import { DETECT_DEFAULT, DETECT_SETS, detectValues } from "../models/detect";
import { setRef } from "../models/sets";

const detect: FigureBuild = {
  build: detectFigure,
  end: (locale, words, input) => {
    const ref = setRef(input, DETECT_SETS, DETECT_DEFAULT);
    return detectValues(ref.id, ref.mode, locale, (name) => words[name] ?? "");
  },
};
export default detect;
