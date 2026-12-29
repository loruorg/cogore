import { CHIP_LEVELS, CHIP_START, chipRead, chipTracks } from "../models/chip";
import { fill, nanos } from "../models/format";
import { type Controller, flag, type Host, slider, stageKit, Track } from "./core";

const TOP = 10;
const SPEED = 95;
/** Seconds the read rests at the level that holds its data, and before the next read. */
const HOLD = 1.1;
const REST = 0.5;
/** Seconds without input before the tour of the levels starts again. */
const RESUME = 8;

/**
 * The chip figure: a read leaves a core and walks outward, L1, L2, L3, main memory, the
 * drive, until a level holds its data; then the answer returns. The tour visits each level
 * in turn; arrow keys or a drag pick one.
 */
export default function chipLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const levels = CHIP_LEVELS.map((_, i) => host.all<SVGPathElement>(`[data-lv="${i}"]`));
  const { head, dram, nvme } = chipTracks(TOP);
  const tracks = CHIP_LEVELS.map((_, i) => {
    const points = i < 3 ? head.slice(0, i + 2) : [...head, ...(i === 3 ? dram : nvme).slice(1)];
    return new Track(host.cam, points);
  });
  // Where each cache level sits along each track (fraction): every track starts with the
  // core and the cache levels, so the read flags the levels it passes.
  const stops = tracks.map((track) =>
    [1, 2, 3].map((k) => (track.lengths[k] ?? track.length) / (track.length || 1)),
  );
  let reduced = host.reduced();
  let target = CHIP_START;
  let touring = !reduced;
  let idle = 0;
  /** "out" toward the level, "hold" at it, "back" to the core, "rest" before the next read. */
  let phase: "out" | "hold" | "back" | "rest" = "hold";
  let s = 1;
  let wait = HOLD;

  const show = (index: number, reached: boolean, at: number) => {
    levels.forEach((elements, i) => {
      const passed = i < index && (reached || at >= (stops[index]?.[i] ?? 1));
      // Main memory sits on its own branch: a read for the drive checks it at the die edge.
      const missed = i === 3 && index === 4 ? reached || at > 0.45 : passed;
      for (const element of elements) {
        flag(element, reached && i === index);
        if (missed && i !== index) element.setAttribute("data-miss", "");
        else element.removeAttribute("data-miss");
      }
    });
  };
  const say = (index: number) => {
    const read = chipRead(index);
    host.say(fill(kit.template, { level: kit.word(read.id), time: nanos(read.ns, host.locale) }));
  };

  const control = slider(host, {
    label: host.stage.dataset.label ?? "",
    min: 0,
    max: CHIP_LEVELS.length - 1,
    step: 1,
    value: target,
    text: (value) => {
      const read = chipRead(value);
      return `${kit.word(read.id)}, ${nanos(read.ns, host.locale)}`;
    },
    change: (value) => {
      touring = false;
      idle = 0;
      target = value;
      phase = "out";
      s = 0;
    },
  });
  say(target);
  // Any input ends the tour, even one that picks the level already shown.
  const stopTour = () => {
    touring = false;
    idle = 0;
  };
  host.stage.addEventListener("keydown", stopTour);
  host.stage.addEventListener("pointerdown", stopTour);

  return {
    tick(dt) {
      if (reduced) {
        show(target, true, 1);
        say(target);
        kit.pool(true);
        return false;
      }
      if (!touring) {
        idle += dt;
        if (idle > RESUME && phase === "rest") {
          touring = true;
          target = -1;
        }
      }
      const track = tracks[Math.max(0, target)] as Track;
      if (phase === "out") {
        s += (SPEED * dt) / Math.max(1, track.length);
        if (s >= 1) {
          s = 1;
          phase = "hold";
          wait = HOLD;
          say(target);
        }
      } else if (phase === "hold") {
        wait -= dt;
        if (wait <= 0) phase = "back";
      } else if (phase === "back") {
        s -= (SPEED * 1.4 * dt) / Math.max(1, track.length);
        if (s <= 0) {
          s = 0;
          phase = "rest";
          wait = REST;
        }
      } else {
        wait -= dt;
        if (wait <= 0 && touring) {
          target = (target + 1) % CHIP_LEVELS.length;
          control.set(target);
          // `set` stops the tour (it is the input path); keep touring.
          touring = true;
          phase = "out";
          s = 0;
        }
      }
      const index = Math.max(0, target);
      show(index, phase === "hold" || phase === "back", s);
      const pool = kit.pool(false, 4);
      if (!pool) return false;
      pool.begin();
      if (phase !== "rest") {
        const current = tracks[index] as Track;
        const [x, y, a] = current.at(s);
        pool.draw(x, y, phase === "back" ? a + 180 : a, phase === "back");
      }
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      touring = !value;
      phase = value ? "hold" : "rest";
      wait = REST;
      if (value) kit.restore();
    },
    destroy() {
      host.stage.removeEventListener("keydown", stopTour);
      host.stage.removeEventListener("pointerdown", stopTour);
      control.release();
      kit.restore();
    },
  };
}
