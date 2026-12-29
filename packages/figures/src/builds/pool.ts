import type { FigureBuild } from "../figure";
import { poolFigure } from "../figures/pool";
import { POOL_DEFAULT, POOL_SETS, poolValues } from "../models/pool";
import { setRef } from "../models/sets";

const pool: FigureBuild = {
  build: poolFigure,
  end: (locale, words, input) => {
    const ref = setRef(input, POOL_SETS, POOL_DEFAULT);
    return poolValues(ref.id, ref.mode, locale, (name) => words[name] ?? "");
  },
};
export default pool;
