import type { FigureBuild } from "../figure";
import { streamsFigure } from "../figures/streams";
import { latency, num } from "../models/format";
import { STREAMS, streams } from "../models/streams";

const streamsBuild: FigureBuild = {
  build: streamsFigure,
  end: (locale) => {
    const model = streams(STREAMS.start);
    return {
      protocol: model.name,
      connections: num(model.connections, locale),
      trips: num(model.trips, locale),
      time: latency(model.ms, locale),
    };
  },
};
export default streamsBuild;
