import { fill, num } from "../models/format";
import { stageLoad, unpackStages } from "../models/stages";
import { attr, type Controller, type Host, landing, MarkPool, seeded, slider } from "./core";
import { PathTrack } from "./kit4";

const SPEED = 70;
const LAND = 0.4;
/** Seconds on each stage while the strip plays by itself; the last stage holds longer. */
const HOLD = 2.6;
const HOLD_LAST = 3.6;

interface Flow {
  /** Tracks one after another, from a source outward. */
  tracks: PathTrack[];
}

interface Mark {
  flow: Flow;
  leg: number;
  s: number;
}

/**
 * The stage strip: the system grows stage by stage. Parts of the next stage land, their
 * links show, and requests leave each source along the given links. It plays by itself until
 * the reader steps with a tap, a drag or the arrow keys; then it stays where the reader is.
 */
export default function stagesLive(host: Host): Controller {
  const stages = unpackStages(host.svg.dataset.stages ?? "");
  const total = Math.max(1, stages.length);
  const parts = host.all<SVGGElement>('[data-k^="p-"]');
  const links = host.all<SVGPathElement>("[data-link]");
  const stubs = host.all<SVGPathElement>("[data-stub]");
  const layer = host.find<SVGGElement>('[data-k="marks"]');
  const readout = host.root.querySelector<HTMLElement>("[data-fx-readout]");
  const template = readout?.dataset.template ?? "";
  const words = { load: readout?.dataset.wLoad ?? "", lab: readout?.dataset.wLab ?? "" };
  const stageOf = (element: Element) => Number(element.getAttribute("data-st") ?? 0);
  const fails = parts.map((part) =>
    (part.getAttribute("data-fails") ?? "").split(" ").filter(Boolean).map(Number),
  );
  const tracks = links.map((link) => PathTrack.of(link));
  const random = seeded(9);
  let reduced = host.reduced();
  let current = total - 1;
  let playing = !reduced;
  let hold = HOLD_LAST;
  const placed = parts.map(() => 1);
  let marks: Mark[] = [];
  let pool: MarkPool | null = null;
  const still = layer?.innerHTML ?? "";
  let spawn = 0;

  /** The flows of the current stage: from each visible source along visible links. */
  const flows = (): Flow[] => {
    const out: Flow[] = [];
    const outgoing = (index: number) =>
      links
        .map((link, i) => ({ link, i }))
        .filter(
          ({ link, i }) =>
            Number(link.dataset.from) === index && stageOf(link) <= current && tracks[i],
        );
    parts.forEach((part, index) => {
      if (stageOf(part) > current) return;
      const first = outgoing(index);
      if (!first.length) {
        const stub = stubs.find((path) => Number(path.dataset.stub) === index);
        const track = PathTrack.of(stub);
        if (track && stub && stageOf(stub) <= current) out.push({ tracks: [track] });
        return;
      }
      for (const { i } of first) {
        const chain = [tracks[i] as PathTrack];
        // Follow one more link from the target, so requests run on into the system.
        const next = outgoing(Number(links[i]?.dataset.to))[0];
        if (next) chain.push(tracks[next.i] as PathTrack);
        out.push({ tracks: chain });
      }
    });
    return out;
  };
  let active = flows();

  const go = (stage: number) => {
    const next = Math.min(total - 1, Math.max(0, stage));
    if (next === current) return;
    current = next;
    active = flows();
    marks = marks.filter((mark) => active.includes(mark.flow));
  };
  const control = slider(host, {
    label: host.stage.dataset.label ?? "",
    min: 1,
    max: total,
    step: 1,
    value: current + 1,
    text: (value) => `${num(value, host.locale)} / ${num(total, host.locale)}`,
    change: (value) => {
      playing = false;
      go(value - 1);
    },
  });

  return {
    tick(dt) {
      let settling = false;
      if (playing && !reduced) {
        hold -= dt;
        if (hold <= 0) {
          const next = current >= total - 1 ? 0 : current + 1;
          hold = next === total - 1 ? HOLD_LAST : HOLD;
          go(next);
          control.set(current + 1);
          playing = true;
        }
      }
      parts.forEach((part, i) => {
        const target = stageOf(part) <= current ? 1 : 0;
        const from = placed[i] as number;
        const value = reduced
          ? target
          : Math.min(1, Math.max(0, from + Math.sign(target - from) * (dt / LAND)));
        placed[i] = value;
        if (value !== target) settling = true;
        landing(host.cam, part, value);
        const failed = (fails[i] ?? []).includes(current);
        attr(part, "data-state", failed ? "failed" : null);
      });
      for (const path of [...links, ...stubs])
        attr(path, "style", stageOf(path) <= current ? null : "display:none");
      const row = stages[current] ?? { rate: 0, parts: 0 };
      host.say(
        fill(template, {
          n: num(current + 1, host.locale),
          total: num(total, host.locale),
          parts: num(row.parts, host.locale),
          load: stageLoad(row.rate, host.locale, words, num),
        }),
      );
      if (reduced || !layer) {
        if (pool && layer) {
          layer.innerHTML = still;
          pool = null;
        }
        return settling;
      }
      // More arrivals, more marks: one more mark per second for each power of ten.
      spawn -= dt;
      if (spawn <= 0 && active.length) {
        const every = 1.6 / Math.max(1, Math.log10(Math.max(10, row.rate)) - 1);
        spawn += every / Math.min(4, active.length) + random() * 0.1;
        const flow = active[Math.floor(random() * active.length)] as Flow;
        marks.push({ flow, leg: 0, s: 0 });
      }
      marks = marks.filter((mark) => {
        const track = mark.flow.tracks[mark.leg] as PathTrack;
        mark.s += (SPEED * dt) / Math.max(1, track.length);
        if (mark.s < 1) return true;
        mark.leg += 1;
        mark.s = 0;
        return mark.leg < mark.flow.tracks.length;
      });
      pool ??= new MarkPool(layer, 40);
      pool.begin();
      for (const mark of marks) {
        const [x, y, a] = (mark.flow.tracks[mark.leg] as PathTrack).at(mark.s);
        pool.draw(x, y, a);
      }
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) {
        marks = [];
        playing = false;
        go(total - 1);
        control.set(total);
      }
    },
    destroy() {
      control.release();
      if (layer) layer.innerHTML = still;
    },
  };
}
