import { TOP } from "../figures/layouts";
import { DISK, disk, diskLanes } from "../models/disk";
import { fill, num, span } from "../models/format";
import { attr, type Controller, control, flag, type Host, Runs, stageKit } from "./core";

const SPEED = 90;
const EVERY = 0.2;
/** Screen seconds the full disk keeps failing before the loop starts again. */
const FULL = 2.6;

/**
 * Logs flow from the service to the drive. Kept on the host, the flash cells fill at the
 * write rate until the drive is full; then each write fails and the service stops. Shipped
 * off the host, the drive keeps only the last 20 s and the logs go on to the object store.
 * Arrow keys change the write rate; a tap ships the logs or keeps them.
 */
export default function diskLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const flash = Array.from({ length: DISK.cells }, (_, i) =>
    host.find<SVGPathElement>(`[data-fl="${i}"]`),
  );
  const cold = Array.from({ length: DISK.coldCells }, (_, i) =>
    host.find<SVGPathElement>(`[data-cold="${i}"]`),
  );
  const shipLane = host.find<SVGPathElement>("[data-ship]");
  const service = host.find<SVGGElement>('[data-k="service"]');
  const serviceLamp = service?.querySelector<SVGPathElement>("[data-lamp]") ?? null;
  const lanes = diskLanes();
  const write = kit.track(lanes.write);
  const ship = kit.track(lanes.ship);
  let reduced = host.reduced();
  let rateIndex: number = DISK.start;
  let shipping: boolean = DISK.ship;
  let level: number = DISK.stillFill;
  let shipped = 0;
  let full = 0;
  let next = 0;
  const runs = new Runs();

  const toggle = () => {
    shipping = !shipping;
    full = 0;
  };
  const release = control(
    host,
    "button",
    host.stage.dataset.label ?? "",
    (event) => {
      if (event.key === " " || event.key === "Enter") {
        toggle();
        return true;
      }
      const delta =
        event.key === "ArrowRight" || event.key === "ArrowUp"
          ? 1
          : event.key === "ArrowLeft" || event.key === "ArrowDown"
            ? -1
            : 0;
      if (!delta) return false;
      rateIndex = Math.min(DISK.rates.length - 1, Math.max(0, rateIndex + delta));
      return true;
    },
    toggle,
  );

  return {
    tick(dt) {
      attr(host.stage, "aria-pressed", String(shipping));
      const model = disk(rateIndex, shipping);
      host.say(
        fill(kit.template, {
          rate: num(model.rate, host.locale),
          mode: kit.word(shipping ? "ship" : "keep"),
          verdict: shipping
            ? fill(kit.word("holds"), { mb: num(model.localMb, host.locale) })
            : fill(kit.word("full"), { time: span(model.fullSeconds, host.locale) }),
        }),
      );
      const local = Math.max(1 / DISK.cells, model.localMb / DISK.freeMb);
      if (reduced) {
        level = shipping ? local : DISK.stillFill;
        shipped = shipping ? 0.4 : 0;
        full = 0;
      }
      const lit = Math.round(level * DISK.cells);
      flash.forEach((cell, i) => {
        flag(cell, i < lit);
      });
      const coldLit = Math.round(shipped * DISK.coldCells);
      cold.forEach((cell, i) => {
        flag(cell, i < coldLit);
      });
      attr(shipLane, "class", shipping ? "tr" : "tr lane-off");
      attr(service, "data-state", full > 0 ? "failed" : null);
      attr(serviceLamp, "data-state", full > 0 ? "off" : null);
      const pool = kit.pool(reduced, 32);
      if (!pool) return false;
      const perSecond = model.rate / DISK.freeMb / DISK.screen;
      if (shipping) {
        level += (local - level) * Math.min(1, dt / 0.3);
        shipped += perSecond * 0.3 * dt;
        if (shipped > 1) shipped = 0;
      } else if (full > 0) {
        full -= dt;
        if (full <= 0) {
          full = 0;
          level = 0;
        }
      } else {
        level = Math.min(1, level + perSecond * dt);
        if (level >= 1) full = FULL;
      }
      next -= dt;
      if (next <= 0) {
        next = EVERY;
        runs.add({
          track: write,
          s: 0,
          back: false,
          speed: SPEED,
          tone: full > 0 ? "fail" : "",
          done: () => {
            if (shipping) runs.add({ track: ship, s: 0, back: false, speed: SPEED });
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
      kit.restore();
    },
  };
}
