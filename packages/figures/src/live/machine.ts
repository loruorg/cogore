import { MACHINE_LAYOUT as L, TOP } from "../figures/layouts";
import { MACHINE, machine } from "../models/chapters";
import { fill, latency, num, percent } from "../models/format";
import {
  type Controller,
  flag,
  follow,
  gap,
  type Host,
  heat,
  MarkPool,
  seeded,
  slider,
  Track,
} from "./core";

/** Marks per second for each request per second: a 1/40 sample of the traffic. */
const SAMPLE = 1 / 40;
const SPEED = 90;
const QUEUE_CAP = 9;

interface Job {
  s: number;
  back: boolean;
  /** Seconds left on a core. */
  work: number;
}

/**
 * One machine as an M/M/8 queue in marks: requests arrive at random, take a free core for a
 * random time and leave; when all eight cores are busy they wait in front of the CPU.
 */
export default function oneMachine(host: Host): Controller {
  const { cam } = host;
  const layer = host.find<SVGGElement>('[data-k="marks"]');
  const cpu = host.find<SVGGElement>('[data-k="cpu"]');
  const cores = host.all<SVGPathElement>('[data-q="core"]');
  const readout = host.root.querySelector<HTMLElement>("[data-fx-readout]");
  const template = readout?.dataset.template ?? "{rate} · {util} · {mean}";
  const over = readout?.dataset.wOver ?? "";
  if (!layer) return { tick: () => false };
  const at = (points: readonly (readonly [number, number])[]) =>
    new Track(
      cam,
      points.map(([x, y]) => [x, y, TOP + 0.3] as const),
    );
  const req = at(L.req);
  const resp = at(L.resp);
  const random = seeded(5);
  const still = layer.innerHTML;
  let pool: MarkPool | null = null;
  let reduced = host.reduced();
  let rate: number = MACHINE.start;
  let warm = machine(rate).util;
  let next = 0;
  let moving: Job[] = [];
  let waiting: Job[] = [];
  let busy: Job[] = [];
  const serviceMean = MACHINE.cores / (machine(rate).capacity * SAMPLE);

  const control = slider(host, {
    label: host.stage.dataset.label ?? "",
    min: MACHINE.min,
    max: MACHINE.max,
    step: MACHINE.step,
    value: rate,
    text: (value) => `${num(value, host.locale)} req/s`,
    change: (value) => {
      rate = value;
    },
  });

  const paint = () => {
    const model = machine(rate);
    heat(cpu, warm);
    const lit = reduced ? Math.round(Math.min(1, model.util) * L.cores) : busy.length;
    cores.forEach((core, i) => {
      flag(core, i < lit);
    });
    host.say(
      fill(template, {
        rate: num(rate, host.locale),
        util: percent(Math.min(model.util, 9.99), host.locale),
        mean: Number.isFinite(model.meanMs) ? latency(model.meanMs, host.locale) : over,
      }),
    );
  };

  const simulate = (dt: number) => {
    next -= dt;
    while (next <= 0) {
      next += gap(1 / (rate * SAMPLE), random);
      moving.push({ s: 0, back: false, work: gap(serviceMean, random) });
    }
    const keep: Job[] = [];
    for (const job of moving) {
      job.s += (SPEED * dt) / (job.back ? resp.length : req.length);
      if (job.s < 1) keep.push(job);
      else if (!job.back) {
        if (waiting.length < QUEUE_CAP) waiting.push(job);
      }
    }
    moving = keep;
    for (const job of busy) job.work -= dt;
    const done = busy.filter((job) => job.work <= 0);
    busy = busy.filter((job) => job.work > 0);
    for (let i = 0; i < done.length; i++) moving.push({ s: 0, back: true, work: 0 });
    while (busy.length < L.cores && waiting.length) busy.push(waiting.shift() as Job);
  };

  const draw = () => {
    if (reduced) {
      if (pool) {
        layer.innerHTML = still;
        pool = null;
      }
      return;
    }
    pool ??= new MarkPool(layer, 40);
    pool.begin();
    for (const job of moving) {
      const [x, y, a] = (job.back ? resp : req).at(job.s);
      pool.draw(x, y, a, job.back);
    }
    waiting.forEach((_, rank) => {
      const [x, y, a] = req.at(1 - (rank * 3.6 + 1.8) / req.length);
      pool?.draw(x, y, a, false, rank > 3 ? "slow" : "");
    });
    pool.end();
  };

  return {
    tick(dt) {
      const target = Math.min(1, machine(rate).util);
      warm = reduced ? target : follow(warm, target, dt, 0.6);
      if (!reduced) simulate(dt);
      paint();
      draw();
      return !reduced;
    },
    motion(value) {
      reduced = value;
      if (reduced) {
        moving = [];
        waiting = [];
        busy = [];
      }
    },
    destroy() {
      control.release();
      layer.innerHTML = still;
    },
  };
}
