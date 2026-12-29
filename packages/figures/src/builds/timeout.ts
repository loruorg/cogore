import type { FigureBuild } from "../figure";
import { timeoutFigure } from "../figures/timeout";
import { latency, num, percent } from "../models/format";
import { TIMEOUT, timeout } from "../models/timeout";

const timeoutBuild: FigureBuild = {
  build: timeoutFigure,
  end: (locale) => {
    const model = timeout(TIMEOUT.start);
    return {
      timeout: latency(model.ms, locale),
      held: num(model.held, locale),
      cut: percent(model.cut, locale),
    };
  },
};
export default timeoutBuild;
