import type { Factory } from "@cogore/figures/live/core";

/** Each figure kind loads its own live code, only when the figure comes near the screen. */
const runtimes: Record<string, () => Promise<{ default: Factory }>> = {
  story: () => import("@cogore/figures/live/story"),
  "one-machine": () => import("@cogore/figures/live/machine"),
  caching: () => import("@cogore/figures/live/caching"),
  "many-machines": () => import("@cogore/figures/live/fleet"),
  queues: () => import("@cogore/figures/live/queues"),
  failure: () => import("@cogore/figures/live/failure"),
  copies: () => import("@cogore/figures/live/copies"),
  partitions: () => import("@cogore/figures/live/partitions"),
  planet: () => import("@cogore/figures/live/planet"),
  rack: () => import("@cogore/figures/live/rack"),
  ladder: () => import("@cogore/figures/live/ladder"),
  chip: () => import("@cogore/figures/live/chip"),
  datacenter: () => import("@cogore/figures/live/datacenter"),
  failed: () => import("@cogore/figures/live/failed"),
  ring: () => import("@cogore/figures/live/ring"),
  quorum: () => import("@cogore/figures/live/quorum"),
  valve: () => import("@cogore/figures/live/valve"),
  retries: () => import("@cogore/figures/live/retries"),
  bucket: () => import("@cogore/figures/live/bucket"),
  dedupe: () => import("@cogore/figures/live/dedupe"),
  link: () => import("@cogore/figures/live/link"),
  ttl: () => import("@cogore/figures/live/ttl"),
  tail: () => import("@cogore/figures/live/tail"),
  timeout: () => import("@cogore/figures/live/timeout"),
  lease: () => import("@cogore/figures/live/lease"),
  decode: () => import("@cogore/figures/live/decode"),
  outbox: () => import("@cogore/figures/live/outbox"),
  lookup: () => import("@cogore/figures/live/lookup"),
  disk: () => import("@cogore/figures/live/disk"),
  batch: () => import("@cogore/figures/live/batch"),
  restore: () => import("@cogore/figures/live/restore"),
  probes: () => import("@cogore/figures/live/probes"),
  bill: () => import("@cogore/figures/live/bill"),
  canary: () => import("@cogore/figures/live/canary"),
  streams: () => import("@cogore/figures/live/streams"),
  approval: () => import("@cogore/figures/live/approval"),
  envelope: () => import("@cogore/figures/live/envelope"),
  reader: () => import("@cogore/figures/live/reader"),
  docs: () => import("@cogore/figures/live/docs"),
  skew: () => import("@cogore/figures/live/skew"),
  embed: () => import("@cogore/figures/live/embed"),
  stages: () => import("@cogore/figures/live/stages"),
  hitpath: () => import("@cogore/figures/live/hitpath"),
  spread: () => import("@cogore/figures/live/spread"),
  hops: () => import("@cogore/figures/live/hops"),
  detect: () => import("@cogore/figures/live/detect"),
  notfound: () => import("@cogore/figures/live/notfound"),
  drain: () => import("@cogore/figures/live/drain"),
  ranks: () => import("@cogore/figures/live/ranks"),
  duel: () => import("@cogore/figures/live/duel"),
  pool: () => import("@cogore/figures/live/pool"),
};

/** Starts the live figure inside `slot` once it is near the viewport. Returns a stop function. */
export function startFigure(slot: Element): () => void {
  const root = slot.matches("[data-figure]") ? slot : slot.querySelector("[data-figure]");
  if (!(root instanceof HTMLElement) || root.dataset.fxLive !== undefined) return () => {};
  const load = runtimes[root.dataset.figure ?? ""];
  if (!load) return () => {};
  let stop = () => {};
  let stopped = false;
  const near = new IntersectionObserver(
    (entries) => {
      if (!entries.some((entry) => entry.isIntersecting)) return;
      near.disconnect();
      void Promise.all([load(), import("@cogore/figures/live/core")])
        .then(([runtime, core]) => {
          if (!stopped) stop = core.start(root, runtime.default);
        })
        .catch(() => {
          // The static figure stays. It is complete without motion.
        });
    },
    { rootMargin: "240px 0px" },
  );
  near.observe(root);
  return () => {
    stopped = true;
    near.disconnect();
    stop();
  };
}

/** Starts every figure on the page (Astro pages without an island). */
export function startFigures(scope: ParentNode = document): void {
  for (const root of scope.querySelectorAll("[data-figure]")) startFigure(root);
}
