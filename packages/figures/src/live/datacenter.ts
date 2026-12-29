import {
  DC,
  DC_START,
  FAULTS,
  DC_LAYOUT as L,
  PLACEMENT_IDS,
  PLACEMENTS,
  rackUp,
  rackX,
  rowLines,
  survivors,
} from "../models/datacenter";
import { fill, num } from "../models/format";
import { attr, type Controller, control, gap, type Host, seeded, stageKit, Track } from "./core";

const SPEED = 120;
/** Seconds between two racks of a row going dark. */
const HOP = 0.09;

interface Mark {
  track: Track;
  s: number;
  back: boolean;
  power: boolean;
}

/**
 * The datacenter floor: a tap applies the next fault (the switch of rack A2, then feed A,
 * then all heal); arrow keys move the three replicas: one rack, one row, both rows. The
 * readout counts the replicas that still serve.
 */
export default function datacenterLive(host: Host): Controller {
  const kit = stageKit(host, 0);
  const { cam } = host;
  const racks = Array.from({ length: DC.rows }, (_, row) =>
    Array.from({ length: DC.racks }, (_, k) => {
      const part = host.find<SVGGElement>(`[data-k="rack-${row}-${k}"]`);
      return {
        row,
        k,
        part,
        slots: part ? [...part.querySelectorAll<SVGPathElement>("[data-slot]")] : [],
        lamp: part?.querySelector<SVGPathElement>("[data-lamp]") ?? null,
        down: false,
        timer: 0,
      };
    }),
  ).flat();
  const feeds = L.feeds.map((_, row) => ({
    part: host.find<SVGGElement>(`[data-k="feed-${row}"]`),
    bus: host.find<SVGGElement>(`[data-k="bus-${row}"]`),
  }));
  const spine = L.spine;
  // Requests: up from the spine to the tray, along it, over the cross run, down to the switch.
  const request = (row: number, k: number) => {
    const cx = rackX(k) + L.tray.dx;
    const tor = rowLines(row).tor;
    return new Track(cam, [
      [spine.x + 6, spine.y + 6, L.tray.z + 1.3],
      [spine.x + 6, L.tray.y, L.tray.z + 1.3],
      [cx, L.tray.y, L.tray.z + 1.3],
      [cx, tor, L.tray.z + 2.1],
      [cx, tor, L.rack.h + 2.7],
    ]);
  };
  const requests = racks.map((rack) => request(rack.row, rack.k));
  const power = L.feeds.map((feed, row) => {
    const bus = rowLines(row).bus;
    return new Track(cam, [
      [feed.x, bus, L.busZ + 2.7],
      [rackX(0) - 4, bus, L.busZ + 2.7],
    ]);
  });
  const random = seeded(11);
  let reduced = host.reduced();
  let placement = DC_START;
  let step = 0;
  let marks: Mark[] = [];
  let nextReq = 0;
  let nextPower = 0;
  let turn = 0;

  const release = control(
    host,
    "button",
    host.stage.dataset.label ?? "",
    (event) => {
      if (event.key === " " || event.key === "Enter") {
        step = (step + 1) % FAULTS.length;
        return true;
      }
      const delta =
        event.key === "ArrowRight" || event.key === "ArrowUp"
          ? 1
          : event.key === "ArrowLeft" || event.key === "ArrowDown"
            ? -1
            : 0;
      if (!delta) return false;
      placement = Math.min(PLACEMENTS.length - 1, Math.max(0, placement + delta));
      return true;
    },
    () => {
      step = (step + 1) % FAULTS.length;
    },
  );

  return {
    tick(dt) {
      let settling = false;
      const slots = PLACEMENTS[placement] ?? [];
      for (const rack of racks) {
        const target = !rackUp(rack.row, rack.k, step);
        if (target !== rack.down) {
          // A feed darkens its row from the cabinet end, one rack per hop.
          if (rack.timer <= 0) rack.timer = reduced || !target ? 1e-6 : (DC.racks - rack.k) * HOP;
          rack.timer -= dt;
          if (rack.timer <= 0) {
            rack.down = target;
            rack.timer = 0;
          } else settling = true;
        }
        attr(rack.part, "data-state", rack.down ? "failed" : null);
        attr(rack.lamp, "data-state", rack.down ? "off" : null);
        const holds = slots.filter((slot) => slot.row === rack.row && slot.rack === rack.k).length;
        rack.slots.forEach((slot, i) => {
          attr(slot, "data-on", i < holds ? "" : null);
        });
      }
      feeds.forEach((feed, row) => {
        const off = step >= 2 && row === DC.badRow;
        attr(feed.part, "data-state", off ? "failed" : null);
        attr(feed.bus, "data-state", off ? "failed" : null);
      });
      const live = survivors(placement, step);
      host.say(
        fill(kit.template, {
          place: kit.word(PLACEMENT_IDS[placement] ?? "two-rows"),
          up: num(live.up, host.locale),
          total: num(live.total, host.locale),
          verdict: kit.word(live.served ? "served" : "short"),
        }),
      );
      attr(
        host.stage,
        "aria-description",
        `${kit.word(PLACEMENT_IDS[placement] ?? "two-rows")}, ${kit.word(FAULTS[step] ?? "none")}`,
      );
      const pool = kit.pool(reduced, 40);
      if (!pool) return settling;
      // Requests go round robin to the replicas whose rack is up.
      const targets = slots.filter((slot) =>
        racks.some((rack) => rack.row === slot.row && rack.k === slot.rack && !rack.down),
      );
      nextReq -= dt;
      while (nextReq <= 0) {
        nextReq += gap(0.28, random);
        const slot = targets[turn % Math.max(1, targets.length)];
        turn += 1;
        if (!slot) continue;
        const index = racks.findIndex((rack) => rack.row === slot.row && rack.k === slot.rack);
        const track = requests[index];
        if (track) marks.push({ track, s: 0, back: false, power: false });
      }
      nextPower -= dt;
      while (nextPower <= 0) {
        nextPower += 0.45;
        power.forEach((track, row) => {
          if (!(step >= 2 && row === DC.badRow))
            marks.push({ track, s: 0, back: false, power: true });
        });
      }
      marks = marks.filter((mark) => {
        mark.s += (SPEED * dt) / Math.max(1, mark.track.length);
        if (mark.s < 1) return true;
        if (mark.power || mark.back) return false;
        mark.back = true;
        mark.s = 0;
        return true;
      });
      // A dead row drops the power and the requests on its way.
      marks = marks.filter((mark) => !(mark.power && step >= 2 && mark.track === power[DC.badRow]));
      pool.begin();
      for (const mark of marks) {
        const [x, y, a] = mark.track.at(mark.back ? 1 - mark.s : mark.s);
        pool.draw(x, y, mark.back ? a + 180 : a, mark.back || mark.power);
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
