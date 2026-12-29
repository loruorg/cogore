import type { FigureBuild, FigureKind } from "@cogore/figures";
import { cardFrom, type FigureTexts } from "./card";

/** The drawing code of each kind, one chunk per kind plus the shared kit. */
const loaders: Record<FigureKind, () => Promise<{ default: FigureBuild }>> = {
  story: () => import("@cogore/figures/builds/story"),
  "one-machine": () => import("@cogore/figures/builds/one-machine"),
  caching: () => import("@cogore/figures/builds/caching"),
  "many-machines": () => import("@cogore/figures/builds/many-machines"),
  queues: () => import("@cogore/figures/builds/queues"),
  failure: () => import("@cogore/figures/builds/failure"),
  copies: () => import("@cogore/figures/builds/copies"),
  partitions: () => import("@cogore/figures/builds/partitions"),
  planet: () => import("@cogore/figures/builds/planet"),
  rack: () => import("@cogore/figures/builds/rack"),
  ladder: () => import("@cogore/figures/builds/ladder"),
  chip: () => import("@cogore/figures/builds/chip"),
  datacenter: () => import("@cogore/figures/builds/datacenter"),
  failed: () => import("@cogore/figures/builds/failed"),
  ring: () => import("@cogore/figures/builds/ring"),
  quorum: () => import("@cogore/figures/builds/quorum"),
  valve: () => import("@cogore/figures/builds/valve"),
  retries: () => import("@cogore/figures/builds/retries"),
  bucket: () => import("@cogore/figures/builds/bucket"),
  dedupe: () => import("@cogore/figures/builds/dedupe"),
  link: () => import("@cogore/figures/builds/link"),
  ttl: () => import("@cogore/figures/builds/ttl"),
  tail: () => import("@cogore/figures/builds/tail"),
  timeout: () => import("@cogore/figures/builds/timeout"),
  lease: () => import("@cogore/figures/builds/lease"),
  decode: () => import("@cogore/figures/builds/decode"),
  outbox: () => import("@cogore/figures/builds/outbox"),
  lookup: () => import("@cogore/figures/builds/lookup"),
  disk: () => import("@cogore/figures/builds/disk"),
  batch: () => import("@cogore/figures/builds/batch"),
  restore: () => import("@cogore/figures/builds/restore"),
  probes: () => import("@cogore/figures/builds/probes"),
  bill: () => import("@cogore/figures/builds/bill"),
  canary: () => import("@cogore/figures/builds/canary"),
  streams: () => import("@cogore/figures/builds/streams"),
  approval: () => import("@cogore/figures/builds/approval"),
  envelope: () => import("@cogore/figures/builds/envelope"),
  reader: () => import("@cogore/figures/builds/reader"),
  docs: () => import("@cogore/figures/builds/docs"),
  skew: () => import("@cogore/figures/builds/skew"),
  embed: () => import("@cogore/figures/builds/embed"),
  stages: () => import("@cogore/figures/builds/stages"),
  hitpath: () => import("@cogore/figures/builds/hitpath"),
  spread: () => import("@cogore/figures/builds/spread"),
  hops: () => import("@cogore/figures/builds/hops"),
  detect: () => import("@cogore/figures/builds/detect"),
  notfound: () => import("@cogore/figures/builds/notfound"),
  drain: () => import("@cogore/figures/builds/drain"),
  ranks: () => import("@cogore/figures/builds/ranks"),
  duel: () => import("@cogore/figures/builds/duel"),
  pool: () => import("@cogore/figures/builds/pool"),
};

/** Client. Draws a card when a lazy slot comes near the screen. */
export async function drawCard(
  kind: FigureKind,
  texts: FigureTexts,
  locale = "en",
  data?: unknown,
): Promise<string> {
  const figure = (await loaders[kind]()).default;
  return cardFrom(figure, kind, texts, locale, "", data);
}
