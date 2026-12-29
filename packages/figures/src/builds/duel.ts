import type { FigureBuild } from "../figure";
import { duelFigure } from "../figures/duel";
import { DUEL, duel } from "../models/duel";
import { num } from "../models/format";

const duelBuild: FigureBuild = {
  build: duelFigure,
  end: (locale, words) => {
    const result = duel(DUEL.start);
    return {
      mode: words[`m${DUEL.start}`] ?? "",
      a: num(result.a, locale),
      b: num(result.b, locale),
      result: words[result.winner] ?? "",
    };
  },
};
export default duelBuild;
