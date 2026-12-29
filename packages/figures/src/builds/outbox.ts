import type { FigureBuild } from "../figure";
import { outboxFigure } from "../figures/outbox";
import { num } from "../models/format";
import { OUTBOX, outbox } from "../models/outbox";

const outboxBuild: FigureBuild = {
  build: outboxFigure,
  end: (locale, words) => {
    const model = outbox(OUTBOX.start);
    return {
      mode: words[model.on ? "on" : "off"] ?? "",
      orders: num(model.orders, locale),
      events: num(model.events, locale),
      lost: num(model.lost, locale),
    };
  },
};
export default outboxBuild;
