import type { FigureBuild } from "../figure";
import { stagesFigure, stagesInput } from "../figures/stages";
import { num } from "../models/format";
import { stageLoad } from "../models/stages";

const stagesBuild: FigureBuild = {
  build: stagesFigure,
  end: (locale, words, input) => {
    const { data } = stagesInput(input);
    const total = data.stages.length;
    const last = data.stages[total - 1];
    return {
      n: num(total, locale),
      total: num(total, locale),
      parts: num(last?.parts ?? 0, locale),
      load: stageLoad(last?.rate ?? 0, locale, words, num),
    };
  },
};
export default stagesBuild;
