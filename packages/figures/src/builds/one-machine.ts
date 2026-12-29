import type { FigureBuild } from "../figure";
import { machineFigure } from "../figures/machine";
import { MACHINE, machine } from "../models/chapters";
import { latency, num, percent } from "../models/format";

const oneMachine: FigureBuild = {
  build: machineFigure,
  end: (locale, words) => {
    const model = machine(MACHINE.start);
    return {
      rate: num(MACHINE.start, locale),
      util: percent(model.util, locale),
      mean: Number.isFinite(model.meanMs) ? latency(model.meanMs, locale) : (words.over ?? ""),
    };
  },
};
export default oneMachine;
