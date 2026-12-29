import type { FigureBuild } from "../figure";
import { billFigure } from "../figures/bill";
import { BILL, bill } from "../models/bill";
import { fill, num } from "../models/format";

const billBuild: FigureBuild = {
  build: billFigure,
  end: (locale, words) => {
    const model = bill(BILL.start, BILL.runtime);
    return {
      load: num(model.load, locale),
      runtime: words[model.runtime] ?? "",
      hosts: fill(words[model.hosts === 1 ? "host" : "hosts"] ?? "", {
        n: num(model.hosts, locale),
      }),
      cost: num(model.cost, locale),
    };
  },
};
export default billBuild;
