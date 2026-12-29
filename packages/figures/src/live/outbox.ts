import { TOP } from "../figures/layouts";
import { fill, num } from "../models/format";
import { crashesAfter, OUTBOX, outbox, outboxLanes } from "../models/outbox";
import { attr, type Controller, control, type Host, Runs, stageKit } from "./core";

const SPEED = 85;
const EVERY = 0.75;
const POLL = 0.45;
const DOWN = 0.8;
const HOLD = 1.6;

/**
 * Orders arrive one by one. With the outbox, the order row and its event row commit
 * together (one mark), and the publisher sends each event row to the broker. Without it,
 * the service writes the row, then sends the event itself; when it crashes between the two
 * steps, the row stays without an event (a hot row). A tap turns the outbox on or off.
 */
export default function outboxLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const pick = (name: string) =>
    Array.from({ length: OUTBOX.orders }, (_, k) => host.find<SVGPathElement>(`[${name}="${k}"]`));
  const rows = pick("data-row");
  const events = pick("data-ev");
  const msgs = pick("data-msg");
  const service = host.find<SVGGElement>('[data-k="service"]');
  const lamp = service?.querySelector<SVGPathElement>("[data-lamp]") ?? null;
  const lanes = outboxLanes();
  const track = {
    in: kit.track(lanes.in),
    commit: kit.track(lanes.commit),
    read: kit.track(lanes.read),
    feed: kit.track(lanes.feed),
    direct: kit.track(lanes.direct),
  };
  let reduced = host.reduced();
  let on: boolean = OUTBOX.start;
  /** Row states: 0 empty, 1 with event, 2 without event. Event rows: 0, 1 waiting, 2 sent. */
  const row: number[] = [];
  const ev: number[] = [];
  let committed = 0;
  let next = 0;
  let poll = 0;
  let busy = false;
  let down = 0;
  let hold = 0;
  let clockIn = 0;
  const runs = new Runs();

  const end = () => {
    runs.clear();
    for (let k = 0; k < OUTBOX.orders; k++) {
      row[k] = on || !crashesAfter(k) ? 1 : 2;
      ev[k] = on ? 2 : 0;
    }
    committed = OUTBOX.orders;
    next = OUTBOX.orders;
    msgCount = outbox(on).events;
    busy = false;
    down = 0;
    hold = 0;
  };
  let msgCount: number = OUTBOX.orders;
  end();

  const restart = () => {
    runs.clear();
    row.fill(0);
    ev.fill(0);
    committed = 0;
    next = 0;
    msgCount = 0;
    busy = false;
    down = 0;
    hold = 0;
    clockIn = 0;
  };
  const flip = () => {
    on = !on;
    if (reduced) end();
    else restart();
  };
  const release = control(
    host,
    "switch",
    host.stage.dataset.label ?? "",
    (event) => {
      if (event.key !== " " && event.key !== "Enter") return false;
      flip();
      return true;
    },
    flip,
  );

  const order = (k: number) => {
    runs.add({
      track: track.in,
      s: 0,
      back: false,
      speed: SPEED,
      done: () =>
        runs.add({
          track: track.commit,
          s: 0,
          back: false,
          speed: SPEED,
          done: () => {
            committed = Math.max(committed, k + 1);
            const crash = crashesAfter(k);
            if (crash) down = DOWN;
            if (on) {
              row[k] = 1;
              ev[k] = 1;
              return;
            }
            row[k] = crash ? 2 : 1;
            if (crash) return;
            runs.add({
              track: track.direct,
              s: 0,
              back: false,
              speed: SPEED,
              done: () => {
                msgCount += 1;
              },
            });
          },
        }),
    });
  };

  return {
    tick(dt) {
      attr(host.stage, "aria-checked", String(on));
      const counts = outbox(on, committed);
      host.say(
        fill(kit.template, {
          mode: kit.word(on ? "on" : "off"),
          orders: num(counts.orders, host.locale),
          events: num(counts.events, host.locale),
          lost: num(counts.lost, host.locale),
        }),
      );
      rows.forEach((cell, k) => {
        attr(cell, "data-on", row[k] === 1 ? "" : null);
        attr(cell, "data-bad", row[k] === 2 ? "" : null);
      });
      events.forEach((cell, k) => {
        attr(cell, "data-on", ev[k] === 1 ? "" : null);
        attr(cell, "data-done", ev[k] === 2 ? "" : null);
      });
      msgs.forEach((cell, k) => {
        attr(cell, "data-on", k < msgCount ? "" : null);
      });
      attr(service, "data-state", down > 0 ? "failed" : null);
      attr(lamp, "data-state", down > 0 ? "off" : null);
      const pool = kit.pool(reduced, 24);
      if (!pool) return false;
      down = Math.max(0, down - dt);
      // A crashed service takes no order until it is back.
      clockIn -= dt;
      if (next < OUTBOX.orders && clockIn <= 0 && down <= 0) {
        clockIn = EVERY;
        order(next);
        next += 1;
      }
      // The publisher sends the oldest event row that waits.
      poll -= dt;
      if (on && !busy && poll <= 0) {
        poll = POLL;
        const k = ev.indexOf(1);
        if (k >= 0) {
          busy = true;
          runs.add({
            track: track.read,
            s: 0,
            back: false,
            speed: SPEED,
            done: () =>
              runs.add({
                track: track.feed,
                s: 0,
                back: false,
                speed: SPEED,
                done: () => {
                  ev[k] = 2;
                  msgCount += 1;
                  busy = false;
                },
              }),
          });
        }
      }
      if (next >= OUTBOX.orders && !runs.items.length && (!on || ev.indexOf(1) < 0)) {
        hold += dt;
        if (hold >= HOLD) restart();
      }
      runs.step(dt);
      pool.begin();
      runs.draw(pool);
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) end();
    },
    destroy() {
      release();
      kit.restore();
    },
  };
}
