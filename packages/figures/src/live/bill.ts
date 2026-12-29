import { TOP } from "../figures/layouts";
import { BILL, bill, busRoute, BILL_LAYOUT as L } from "../models/bill";
import { fill, num } from "../models/format";
import {
  attr,
  type Controller,
  control,
  flag,
  follow,
  type Host,
  heat,
  landing,
  Runs,
  stageKit,
  type Track,
} from "./core";

const SPEED = 110;
const LAND = 0.4;
/** One mark per 700 requests. */
const SAMPLE = 1 / 700;

/**
 * Requests enter the balancer and go round robin to the hosts on the bus. When the load or
 * the runtime changes, hosts land on or lift from their sockets, the bill meter lights one
 * coin per host, and each host heats with its CPU use. Arrow keys change the load; a tap,
 * Space or Enter changes the runtime.
 */
export default function billLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const sockets = Array.from({ length: BILL.sockets }, (_, i) => i);
  const parts = sockets.map((i) => host.find<SVGGElement>(`[data-k="host-${i}"]`));
  const coins = sockets.map((k) => host.find<SVGPathElement>(`[data-coin="${k}"]`));
  const { balancer: lb } = L;
  const ask = kit.track([
    [33.2, L.ask],
    [lb.x - 1, L.ask],
  ]);
  const answer = kit.track([
    [lb.x - 1, L.answer],
    [33.2, L.answer],
  ]);
  const routes: Track[] = sockets.map((i) => kit.track(busRoute(i)));
  let reduced = host.reduced();
  let loadIndex: number = BILL.start;
  let runtime: number = BILL.runtime;
  const first = bill(loadIndex, runtime);
  const placed = sockets.map((i): number => (i < first.hosts ? 1 : 0));
  const warm = sockets.map(() => first.use);
  const runs = new Runs();
  let next = 0;
  let turn = 0;

  const swap = () => {
    runtime = runtime ? 0 : 1;
  };
  const release = control(
    host,
    "button",
    host.stage.dataset.label ?? "",
    (event) => {
      if (event.key === " " || event.key === "Enter") {
        swap();
        return true;
      }
      const delta =
        event.key === "ArrowRight" || event.key === "ArrowUp"
          ? 1
          : event.key === "ArrowLeft" || event.key === "ArrowDown"
            ? -1
            : 0;
      if (!delta) return false;
      loadIndex = Math.min(BILL.loads.length - 1, Math.max(0, loadIndex + delta));
      return true;
    },
    swap,
  );

  return {
    tick(dt) {
      const model = bill(loadIndex, runtime);
      const runtimeWord = kit.word(model.runtime);
      host.say(
        fill(kit.template, {
          load: num(model.load, host.locale),
          runtime: runtimeWord,
          hosts: fill(kit.word(model.hosts === 1 ? "host" : "hosts"), {
            n: num(model.hosts, host.locale),
          }),
          cost: num(model.cost, host.locale),
        }),
      );
      attr(host.stage, "aria-description", `${num(model.load, host.locale)} req/s, ${runtimeWord}`);
      coins.forEach((coin, k) => {
        flag(coin, k < model.hosts);
      });
      let settling = false;
      parts.forEach((part, i) => {
        const target = i < model.hosts ? 1 : 0;
        const now = placed[i] as number;
        const value = reduced
          ? target
          : Math.min(1, Math.max(0, now + Math.sign(target - now) * (dt / LAND)));
        placed[i] = value;
        warm[i] = reduced ? model.use : follow(warm[i] as number, model.use, dt, 0.4);
        if (value !== target || warm[i] !== model.use) settling = true;
        if (part) {
          landing(host.cam, part, value);
          heat(part, warm[i] as number);
        }
      });
      const pool = kit.pool(reduced, 32);
      if (!pool) return settling;
      next -= dt;
      while (next <= 0) {
        next += 1 / (model.load * SAMPLE);
        runs.add({
          track: ask,
          s: 0,
          back: false,
          speed: SPEED,
          done: () => {
            const route = routes[turn++ % Math.max(1, bill(loadIndex, runtime).hosts)] as Track;
            runs.add({
              track: route,
              s: 0,
              back: false,
              speed: SPEED,
              done: () =>
                runs.add({
                  track: route,
                  s: 0,
                  back: true,
                  speed: SPEED,
                  done: () => runs.add({ track: answer, s: 0, back: false, speed: SPEED }),
                }),
            });
          },
        });
      }
      runs.step(dt);
      pool.begin();
      runs.draw(pool);
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) runs.clear();
    },
    destroy() {
      release();
      host.stage.removeAttribute("aria-description");
      kit.restore();
    },
  };
}
