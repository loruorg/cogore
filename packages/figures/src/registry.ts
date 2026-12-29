import approval from "./builds/approval";
import batch from "./builds/batch";
import bill from "./builds/bill";
import bucket from "./builds/bucket";
import caching from "./builds/caching";
import canary from "./builds/canary";
import chip from "./builds/chip";
import copies from "./builds/copies";
import datacenter from "./builds/datacenter";
import decode from "./builds/decode";
import dedupe from "./builds/dedupe";
import detect from "./builds/detect";
import disk from "./builds/disk";
import docs from "./builds/docs";
import drain from "./builds/drain";
import duel from "./builds/duel";
import embed from "./builds/embed";
import envelope from "./builds/envelope";
import failed from "./builds/failed";
import failure from "./builds/failure";
import hitpath from "./builds/hitpath";
import hops from "./builds/hops";
import ladder from "./builds/ladder";
import lease from "./builds/lease";
import link from "./builds/link";
import lookup from "./builds/lookup";
import manyMachines from "./builds/many-machines";
import notfound from "./builds/notfound";
import oneMachine from "./builds/one-machine";
import outbox from "./builds/outbox";
import partitions from "./builds/partitions";
import planet from "./builds/planet";
import pool from "./builds/pool";
import probes from "./builds/probes";
import queues from "./builds/queues";
import quorum from "./builds/quorum";
import rack from "./builds/rack";
import ranks from "./builds/ranks";
import reader from "./builds/reader";
import restore from "./builds/restore";
import retries from "./builds/retries";
import ring from "./builds/ring";
import skew from "./builds/skew";
import spread from "./builds/spread";
import stages from "./builds/stages";
import story from "./builds/story";
import streams from "./builds/streams";
import tail from "./builds/tail";
import timeout from "./builds/timeout";
import ttl from "./builds/ttl";
import valve from "./builds/valve";
import type { FigureBuild, FigureKind } from "./figure";

export type { FigureBuild };

/**
 * Build side of every figure (server). One module per kind in `./builds`, so a client that
 * draws one figure loads only that figure's drawing code.
 */
export const builds: Record<FigureKind, FigureBuild> = {
  story,
  "one-machine": oneMachine,
  caching,
  "many-machines": manyMachines,
  queues,
  failure,
  copies,
  partitions,
  planet,
  rack,
  ladder,
  chip,
  datacenter,
  failed,
  ring,
  quorum,
  valve,
  retries,
  bucket,
  dedupe,
  link,
  ttl,
  tail,
  timeout,
  lease,
  decode,
  outbox,
  lookup,
  disk,
  batch,
  restore,
  probes,
  bill,
  canary,
  streams,
  approval,
  envelope,
  reader,
  docs,
  skew,
  embed,
  stages,
  hitpath,
  spread,
  hops,
  detect,
  notfound,
  drain,
  ranks,
  duel,
  pool,
};
