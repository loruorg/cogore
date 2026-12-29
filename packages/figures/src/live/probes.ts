import { TOP } from "../figures/layouts";
import { fill, percent } from "../models/format";
import { PROBES, probeLanes, probes, RESOURCES, type Resource } from "../models/probes";
import { attr, type Controller, control, type Host, Runs, seeded, stageKit } from "./core";

const SPEED = 80;
/** Requests go in a little faster than the disk lets them out: 6 in for 5 out. */
const IN = 0.15;
const OUT = 0.18;

/**
 * Requests pass the CPU and wait at the disk: its queue is full and the answers come back
 * late (hot). The panel shows a meter only where a probe is wired. With one CPU graph the
 * panel shows 40% and nothing else; with a graph for each resource the disk meter is full.
 * A tap wires the other probes or removes them.
 */
export default function probesLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const meters = RESOURCES.map((r) =>
    Array.from({ length: PROBES.cells }, (_, i) =>
      host.find<SVGPathElement>(`[data-mt="${r}-${i}"]`),
    ),
  );
  const wires = RESOURCES.map((r) => host.find<SVGPathElement>(`[data-probe="${r}"]`));
  const lanes = probeLanes();
  const inLane = kit.track(lanes.in);
  const outLane = kit.track(lanes.out);
  const random = seeded(13);
  let reduced = host.reduced();
  let all: boolean = PROBES.start;
  let nextIn = 0;
  let nextOut = 0.1;
  let wobble = 0;
  let shift = 0;
  const runs = new Runs();

  const flip = () => {
    all = !all;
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

  return {
    tick(dt) {
      attr(host.stage, "aria-checked", String(all));
      const model = probes(all);
      const wired = (r: Resource) => all || r === "cpu";
      host.say(
        fill(kit.template, {
          mode: kit.word(all ? "all" : "one"),
          cpu: percent(model.use.cpu, host.locale),
          disk: wired("disk") ? percent(model.use.disk, host.locale) : kit.word("none"),
          verdict: kit.word(model.found ? "found" : "hidden"),
        }),
      );
      RESOURCES.forEach((r, k) => {
        attr(wires[k], "class", wired(r) ? "tr-thin" : "tr-thin lane-off");
        // A live meter moves one cell up or down now and then; the still frame has none.
        const base = Math.round(model.use[r] * PROBES.cells);
        const lit = wired(r)
          ? Math.min(PROBES.cells, base + (r === "disk" || reduced ? 0 : shift))
          : 0;
        meters[k]?.forEach((cell, i) => {
          attr(cell, "data-on", i < lit ? "" : null);
          attr(cell, "data-hot", i < lit && model.use[r] >= 0.9 ? "" : null);
        });
      });
      const pool = kit.pool(reduced, 32);
      if (!pool) return false;
      wobble -= dt;
      if (wobble <= 0) {
        wobble = 0.6 + random() * 0.6;
        shift = random() < 0.5 ? 0 : random() < 0.5 ? -1 : 1;
      }
      nextIn -= dt;
      if (nextIn <= 0) {
        nextIn = IN;
        runs.add({ track: inLane, s: 0, back: false, speed: SPEED });
      }
      nextOut -= dt;
      if (nextOut <= 0) {
        nextOut = OUT;
        runs.add({ track: outLane, s: 0, back: false, speed: SPEED, tone: "slow" });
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
