import type { PartGauge } from "@cogore/schema";
import type { BoardModel } from "../model/board";
import { partCapacity } from "../model/capacity";
import {
  type BoardUnits,
  boardNumber,
  boardUnitDefaults,
  isPathPart,
  type LiveLabels,
  type LivePart,
  unitText,
} from "./scene";

/** Measured request rate on one link, in attempts per second. */
export interface LinkRate {
  rate: number;
  /** The part of `rate` that reads data. */
  reads: number;
}

/**
 * Board text from measured rates: a client shows what it sends, a cache shows its hit share,
 * a part with a plain capacity (`partCapacity`) shows what it serves against that capacity,
 * and other parts show what they receive.
 * Rates round to two significant digits so the text changes only when the value moves.
 */
export function liveLabels(
  model: BoardModel,
  rates: ReadonlyMap<string, LinkRate>,
  gauges?: ReadonlyMap<string, PartGauge>,
  units: BoardUnits = boardUnitDefaults,
  format: (value: number) => string = (value) => boardNumber(value, true),
): LiveLabels {
  const parts = new Map<string, LivePart>(),
    links = new Map<string, string>();
  const flow = new Map<string, { in: number; inReads: number; out: number; outReads: number }>();
  const entry = (id: string) => {
    let found = flow.get(id);
    if (!found) {
      found = { in: 0, inReads: 0, out: 0, outReads: 0 };
      flow.set(id, found);
    }
    return found;
  };
  for (const [id, measured] of rates) {
    const link = model.scene.links.get(id);
    if (!link) continue;
    links.set(id, unitText(units.linkRate, { n: format(measured.rate) }));
    if (link.cut) continue;
    const from = entry(link.from.node),
      to = entry(link.to.node);
    from.out += measured.rate;
    from.outReads += measured.reads;
    to.in += measured.rate;
    to.inReads += measured.reads;
  }
  for (const node of model.scene.nodes.values()) {
    if (node.kind !== "part" || isPathPart(node.type)) continue;
    const measured = flow.get(node.id),
      gauge = gauges?.get(node.id);
    if (!measured && !gauge) continue;
    const cpu = gauge ? gauge.cpu / 255 : undefined;
    const value: LivePart = {};
    if (node.type.startsWith("client.")) {
      if (measured) value.detail = unitText(units.rate, { n: format(measured.out) });
    } else {
      const spec = model.catalog.get(node.type);
      const share = measured && measured.in > 0 ? measured.inReads / measured.in : 1;
      const capacity = measured ? partCapacity(spec, node.props, share) : null;
      if (measured && spec?.behaviour === "cache" && measured.inReads > 0) {
        const hits = Math.max(0, Math.min(1, 1 - measured.outReads / measured.inReads));
        value.detail = unitText(units.hits, {
          n: format(measured.in),
          hits: String(Math.round(hits * 100)),
        });
        value.short = unitText(units.rate, { n: format(measured.in) });
      } else if (measured && capacity && measured.in > 0) {
        // Used against capacity, in the unit that limits the part.
        const used =
          capacity.unit === "reads"
            ? measured.inReads
            : capacity.unit === "writes"
              ? measured.in - measured.inReads
              : measured.in;
        value.detail = unitText(units[capacity.unit], {
          used: format(used),
          capacity: format(capacity.rate),
        });
        value.short = `${format(used)} / ${format(capacity.rate)}`;
        value.load = used / capacity.rate;
      } else if (measured && (measured.in > 0 || measured.out > 0))
        value.detail = unitText(units.rate, { n: format(measured.in || measured.out) });
      if (value.load === undefined && cpu !== undefined) value.load = cpu;
    }
    if (value.detail !== undefined || value.load !== undefined) parts.set(node.id, value);
  }
  return { parts, links };
}

/** True when two label sets draw the same text. */
export function sameLabels(a: LiveLabels | undefined, b: LiveLabels | undefined): boolean {
  if (!a || !b) return a === b;
  if (a.parts.size !== b.parts.size || a.links.size !== b.links.size) return false;
  for (const [id, text] of a.links) if (b.links.get(id) !== text) return false;
  for (const [id, part] of a.parts) {
    const other = b.parts.get(id);
    if (
      !other ||
      other.detail !== part.detail ||
      other.short !== part.short ||
      loadPercent(other.load) !== loadPercent(part.load)
    )
      return false;
  }
  return true;
}

/** The whole percent shown beside a load bar. */
export function loadPercent(load: number | undefined): number | undefined {
  return load === undefined ? undefined : Math.round(Math.max(0, load) * 100);
}
