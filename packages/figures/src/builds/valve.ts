import type { FigureBuild } from "../figure";
import { valveFigure } from "../figures/valve";
import { latency, num, percent } from "../models/format";
import { VALVE, valve } from "../models/valve";

const valveBuild: FigureBuild = {
  build: valveFigure,
  end: (locale) => {
    const model = valve(VALVE.start);
    return {
      size: num(model.size, locale),
      wait: latency(model.waitMs, locale),
      rejected: percent(model.rejected, locale),
    };
  },
};
export default valveBuild;
