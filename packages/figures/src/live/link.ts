import { TOP } from "../figures/layouts";
import { fill, num } from "../models/format";
import { LINK_LAYOUT as L, LINK, laneY, link } from "../models/link";
import { attr, type Controller, control, flag, type Host, stageKit, Track } from "./core";

const SPEED = 70;
/** Seconds between two marks on one lane: a lane carries LINK.lane Mbps. */
const SPACING = LINK.mark / LINK.lane;
const ROOM = 8;

interface Mark {
  lane: number;
  s: number;
}

/**
 * The images leave the card as marks, one per 400 Mbps. Each lane takes a mark every 0.4 s;
 * marks that find no free lane wait in the card's queue (its lit segments); when the queue is
 * full, more images fail. Arrow keys change the images per second; a tap swaps the card.
 */
export default function linkLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const lanes = host.all<SVGPathElement>("[data-lane]");
  const segs = host.all<SVGPathElement>('[data-q="nic"]');
  const nicPart = host.find<SVGGElement>('[data-k="nic"]');
  const { duct } = L;
  const z = TOP + duct.z + duct.h + 0.3;
  const tracks = Array.from(
    { length: L.lanes },
    (_, k) =>
      new Track(host.cam, [
        [duct.x0 + 1, laneY(k), z],
        [duct.x1 - 1, laneY(k), z],
      ]),
  );
  let reduced = host.reduced();
  let rateIndex: number = LINK.start;
  let nicIndex = 0;
  const free = new Array<number>(L.lanes).fill(0);
  let waiting = ROOM;
  let next = 0;
  let marks: Mark[] = [];
  let turn = 0;

  const release = control(
    host,
    "button",
    host.stage.dataset.label ?? "",
    (event) => {
      if (event.key === " " || event.key === "Enter") {
        nicIndex = nicIndex ? 0 : 1;
        return true;
      }
      const delta =
        event.key === "ArrowRight" || event.key === "ArrowUp"
          ? 1
          : event.key === "ArrowLeft" || event.key === "ArrowDown"
            ? -1
            : 0;
      if (!delta) return false;
      rateIndex = Math.min(LINK.rates.length - 1, Math.max(0, rateIndex + delta));
      return true;
    },
    () => {
      nicIndex = nicIndex ? 0 : 1;
    },
  );

  return {
    tick(dt) {
      const model = link(rateIndex, nicIndex);
      lanes.forEach((lane, k) => {
        lane.classList.toggle("lane-off", k >= model.lanes);
      });
      host.say(
        fill(kit.template, {
          rate: num(model.rate, host.locale),
          demand: num(model.demand, host.locale),
          capacity: num(model.capacity, host.locale),
          verdict: kit.word(model.fits ? "fits" : "over"),
        }),
      );
      attr(
        host.stage,
        "aria-description",
        `${num(model.capacity, host.locale)} Mbps, ${num(model.rate, host.locale)}`,
      );
      if (reduced) waiting = model.fits ? 0 : ROOM;
      segs.forEach((seg, i) => {
        flag(seg, i < Math.round(waiting));
      });
      const pool = kit.pool(reduced, 48);
      if (!pool) return false;
      for (let k = 0; k < free.length; k++) free[k] = Math.max(0, (free[k] as number) - dt);
      const send = () => {
        for (let n = 0; n < model.lanes; n++) {
          const k = (turn + n) % model.lanes;
          if ((free[k] as number) <= 0) {
            free[k] = SPACING;
            turn = k + 1;
            marks.push({ lane: k, s: 0 });
            return true;
          }
        }
        return false;
      };
      while (waiting >= 1 && send()) waiting -= 1;
      next -= dt;
      while (next <= 0) {
        next += LINK.mark / model.demand;
        if (!send()) waiting = Math.min(ROOM, waiting + 1);
      }
      if (model.fits) waiting = Math.max(0, waiting - dt * 4);
      heatNic(nicPart, waiting / ROOM);
      marks = marks.filter((mark) => {
        mark.s += (SPEED * dt) / Math.max(1, (tracks[mark.lane] as Track).length);
        return mark.s < 1;
      });
      pool.begin();
      for (const mark of marks) {
        const [x, y, a] = (tracks[mark.lane] as Track).at(mark.s);
        pool.draw(x, y, a);
      }
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) marks = [];
    },
    destroy() {
      release();
      host.stage.removeAttribute("aria-description");
      kit.restore();
    },
  };
}

function heatNic(part: SVGGElement | null, value: number) {
  if (!part) return;
  const text = (Math.round(Math.min(1, value) * 10) / 10).toFixed(1);
  if (part.style.getPropertyValue("--heat") !== text) part.style.setProperty("--heat", text);
}
