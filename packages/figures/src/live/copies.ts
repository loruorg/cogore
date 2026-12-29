import { COPIES_LAYOUT as L, TOP } from "../figures/layouts";
import { COPIES, commitMs } from "../models/chapters";
import { fill, latency, num } from "../models/format";
import { attr, type Controller, flag, type Host, slider, stageKit, type Track } from "./core";

/** Seconds of motion per millisecond of delay, so the far copy is visibly late. */
const SCALE = 0.045;
const WRITE_EVERY = 2.4;
const LAMP_ON = 0.45;
const INPUT_SPEED = 110;

interface Copy {
  track: Track;
  s: number;
  back: boolean;
  /** One-way time in seconds. */
  time: number;
  write: number;
}

interface Write {
  id: number;
  acks: number;
  done: boolean;
}

/**
 * Chapter 6: each write reaches the primary, then copies leave for the near and the far
 * replica; lag shows as distance on the delay line. The write commits when W copies have
 * acknowledged it (the primary counts as one).
 */
export default function copiesLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const lamp = host.find<SVGPathElement>('[data-lamp="commit"]');
  const quorum = host.all<SVGPathElement>('[data-q="quorum"]');
  const input = kit.track(L.in);
  const output = kit.track(L.out);
  const near = kit.track(L.nearRoute);
  const far = kit.track(L.farRoute);
  let reduced = host.reduced();
  let w: number = COPIES.start;
  let clock = WRITE_EVERY - 0.4;
  let lit = 0;
  let ids = 0;
  let incoming: { s: number }[] = [];
  let outgoing: { s: number }[] = [];
  let copies: Copy[] = [];
  let writes: Write[] = [];

  const control = slider(host, {
    label: host.stage.dataset.label ?? "",
    min: 1,
    max: 3,
    step: 1,
    value: w,
    text: (value) => `${num(value, host.locale)} / 3`,
    change: (value) => {
      w = value;
    },
  });

  const ack = (id: number) => {
    const write = writes.find((item) => item.id === id);
    if (!write || write.done) return;
    write.acks += 1;
    if (write.acks >= w) {
      write.done = true;
      lit = LAMP_ON;
      outgoing.push({ s: 0 });
    }
  };

  return {
    tick(dt) {
      quorum.forEach((mark, i) => {
        flag(mark, i < w);
      });
      host.say(
        fill(kit.template, { w: num(w, host.locale), commit: latency(commitMs(w), host.locale) }),
      );
      const pool = kit.pool(reduced);
      if (!pool) {
        lamp?.removeAttribute("data-state");
        return false;
      }
      clock += dt;
      if (clock >= WRITE_EVERY) {
        clock = 0;
        incoming.push({ s: 0 });
      }
      incoming = incoming.filter((item) => {
        item.s += (INPUT_SPEED * dt) / input.length;
        if (item.s < 1) return true;
        // The write lands on the primary: that is one acknowledgment, and two copies leave.
        ids += 1;
        writes = [...writes.slice(-4), { id: ids, acks: 0, done: false }];
        ack(ids);
        copies.push(
          { track: near, s: 0, back: false, time: COPIES.nearMs * SCALE, write: ids },
          { track: far, s: 0, back: false, time: COPIES.farMs * SCALE, write: ids },
        );
        return false;
      });
      copies = copies.filter((copy) => {
        copy.s += dt / copy.time;
        if (copy.s < 1) return true;
        if (!copy.back) {
          copy.back = true;
          copy.s = 0;
          return true;
        }
        ack(copy.write);
        return false;
      });
      outgoing = outgoing.filter((item) => {
        item.s += (INPUT_SPEED * dt) / output.length;
        return item.s < 1;
      });
      lit = Math.max(0, lit - dt);
      attr(lamp, "data-state", lit > 0 ? "on" : "idle");
      pool.begin();
      for (const item of incoming) {
        const [x, y, a] = input.at(item.s);
        pool.draw(x, y, a);
      }
      for (const copy of copies) {
        const [x, y, a] = copy.track.at(copy.back ? 1 - copy.s : copy.s);
        pool.draw(x, y, copy.back ? a + 180 : a, copy.back);
      }
      for (const item of outgoing) {
        const [x, y, a] = output.at(item.s);
        pool.draw(x, y, a, true);
      }
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) {
        incoming = [];
        outgoing = [];
        copies = [];
      }
    },
    destroy() {
      control.release();
      kit.restore();
      lamp?.removeAttribute("data-state");
    },
  };
}
