import type { FigureBuild } from "../figure";
import { fleetFigure } from "../figures/chapters";
import { FLEET, fleet } from "../models/chapters";
import { latency, num, percent } from "../models/format";

const manyMachines: FigureBuild = {
  build: (label) => fleetFigure(label, FLEET.start),
  end: (locale) => {
    const model = fleet(FLEET.start);
    return {
      servers: num(FLEET.start, locale),
      util: percent(model.util, locale),
      p99: latency(model.p99Ms, locale),
    };
  },
};
export default manyMachines;
