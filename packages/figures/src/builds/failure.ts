import type { FigureBuild } from "../figure";
import { failureFigure } from "../figures/chapters";
import { availability, FAILURE } from "../models/chapters";
import { nines, num } from "../models/format";

const failure: FigureBuild = {
  build: failureFigure,
  end: (locale) => ({
    live: num(FAILURE.replicas, locale),
    total: num(FAILURE.replicas, locale),
    avail: nines(availability(FAILURE.replicas), locale),
  }),
};
export default failure;
