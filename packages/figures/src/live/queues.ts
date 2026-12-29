import { QUEUE_LAYOUT as L, TOP } from "../figures/layouts";
import { QUEUE, queueSteady, queueStep, queueWait } from "../models/chapters";
import { fill, latency, num } from "../models/format";
import {
  type Controller,
  flag,
  follow,
  gap,
  type Host,
  heat,
  landing,
  seeded,
  slider,
  stageKit,
  type Track,
} from "./core";

/** One mark per 20 jobs. */
const SAMPLE = 1 / 20;
const SPEED = 110;
const LAND = 0.4;

interface Job {
  s: number;
  worker: number;
  feed: boolean;
}

/**
 * Chapter 4: the producer adds 100 jobs a second, each worker takes 30. The FIFO cells show
 * the depth from the queue model; when it is full the producer has to wait (backpressure).
 */
export default function queuesLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const cells = host.all<SVGPathElement>('[data-q="fifo"]');
  const producer = host.find<SVGGElement>('[data-k="producer"]');
  const parts = L.rows.map((_, i) => host.find<SVGGElement>(`[data-k="worker-${i}"]`));
  const feed = kit.track(L.feed);
  const routes: Track[] = L.routes.map((route) => kit.track(route));
  const random = seeded(4);
  let reduced = host.reduced();
  let workers: number = QUEUE.start;
  let depth = queueSteady(workers);
  const placed: number[] = L.rows.map((_, i) => (i < workers ? 1 : 0));
  let warm = 0;
  let nextIn = 0;
  let nextOut = 0;
  let turn = 0;
  let jobs: Job[] = [];

  const control = slider(host, {
    label: host.stage.dataset.label ?? "",
    min: QUEUE.min,
    max: QUEUE.max,
    step: 1,
    value: workers,
    text: (value) => num(value, host.locale),
    change: (value) => {
      workers = value;
    },
  });

  return {
    tick(dt) {
      depth = reduced ? queueSteady(workers) : queueStep(depth, workers, dt);
      const full = depth >= QUEUE.room - 0.5;
      const lit = Math.round(depth / (QUEUE.room / cells.length));
      cells.forEach((cell, i) => {
        flag(cell, i < lit);
      });
      const busy = Math.min(1, QUEUE.rate / (workers * QUEUE.perWorker));
      warm = reduced ? busy : follow(warm, busy, dt, 0.5);
      // A blocked producer runs hot: it holds work it cannot hand over.
      heat(producer, full ? 0.8 : 0);
      let settling = false;
      parts.forEach((part, i) => {
        const target = i < workers ? 1 : 0;
        const value = reduced
          ? target
          : Math.min(
              1,
              Math.max(
                0,
                (placed[i] as number) + Math.sign(target - (placed[i] as number)) * (dt / LAND),
              ),
            );
        placed[i] = value;
        if (value !== target) settling = true;
        if (part) {
          landing(host.cam, part, value);
          heat(part, warm);
        }
      });
      host.say(
        fill(kit.template, {
          workers: num(workers, host.locale),
          depth: num(Math.round(depth), host.locale),
          wait: latency(queueWait(depth, workers), host.locale),
        }),
      );
      const pool = kit.pool(reduced);
      if (!pool) return settling;
      // Producer marks: blocked ones stack at the FIFO input.
      nextIn -= dt;
      while (nextIn <= 0) {
        nextIn += gap(1 / (QUEUE.rate * SAMPLE), random);
        jobs.push({ s: 0, worker: -1, feed: true });
      }
      nextOut -= dt;
      // Workers take jobs as fast as they can while the queue holds some, else as they come.
      const capacity = workers * QUEUE.perWorker;
      const drain = depth > 1 ? capacity : Math.min(QUEUE.rate, capacity);
      while (nextOut <= 0) {
        nextOut += gap(1 / (drain * SAMPLE), random);
        jobs.push({ s: 0, worker: turn % workers, feed: false });
        turn += 1;
      }
      let waiting = 0;
      jobs = jobs.filter((job) => {
        const track = job.feed ? feed : (routes[job.worker] as Track);
        const limit = job.feed && full ? 1 - (waiting * 3.6 + 2) / feed.length : 1;
        job.s = Math.min(limit, job.s + (SPEED * dt) / track.length);
        if (job.feed && full && job.s >= limit) {
          waiting += 1;
          return waiting <= 4;
        }
        return job.s < 1;
      });
      pool.begin();
      for (const job of jobs) {
        const track = job.feed ? feed : (routes[job.worker] as Track);
        const [x, y, a] = track.at(job.s);
        pool.draw(x, y, a, false, job.feed && full ? "slow" : "");
      }
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) jobs = [];
    },
    destroy() {
      control.release();
      kit.restore();
    },
  };
}
