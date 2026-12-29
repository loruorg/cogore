import type { FigureBuild } from "../figure";
import { envelopeFigure } from "../figures/envelope";
import { callsText, ENVELOPE, envelope } from "../models/envelope";
import { num } from "../models/format";

const envelopeBuild: FigureBuild = {
  build: envelopeFigure,
  end: (locale, words) => {
    const model = envelope(ENVELOPE.start);
    return {
      mode: words[model.mode] ?? "",
      calls: callsText(model.calls, locale),
      limit: num(ENVELOPE.limit, locale),
    };
  },
};
export default envelopeBuild;
