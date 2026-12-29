import { TOP } from "../figures/layouts";
import { fill, num } from "../models/format";
import { attackPasses, pageRoutes, READER, reader, toolRoute } from "../models/reader";
import { attr, type Controller, control, type Host, landing, stageKit, type Track } from "./core";

const SPEED = 90;
/** Screen seconds between two page marks; every second one is an attack. */
const EVERY = 0.45;
/** Seconds a lamp stays hot after an attack reaches its part. */
const HOT = 1.6;
const LAND = 0.4;

type Leg = "page" | "reader" | "summary" | "agent" | "tool";

interface Mark {
  leg: Leg;
  s: number;
  attack: boolean;
  pass: boolean;
  tool: number;
}

/**
 * The page sends what it says toward the agent: plain text (signal) and hidden orders (hot).
 * The filter stops most known attacks (they turn fail). With the reader on, every passed
 * attack stops at the reader, and only a summary goes on to the agent. Without it, a passed
 * attack reaches the agent and then a tool, and that tool's lamp turns hot. A tap switches.
 */
export default function readerLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const part = host.find<SVGGElement>('[data-k="reader"]');
  const readerLamp = part?.querySelector<SVGPathElement>("[data-lamp]") ?? null;
  const agentLamp = host.find<SVGPathElement>('[data-k="agent"] [data-lamp]');
  const toolLamps = Array.from({ length: READER.tools }, (_, t) =>
    host.find<SVGPathElement>(`[data-k="tool-${t}"] [data-lamp]`),
  );
  const r = pageRoutes();
  const tracks: Record<Exclude<Leg, "tool">, Track> = {
    page: kit.track(r.toFilter),
    reader: kit.track(r.toReader),
    summary: kit.track(r.fromReader),
    agent: kit.track(r.toAgent),
  };
  const tools = Array.from({ length: READER.tools }, (_, t) => kit.track(toolRoute(t)));
  let reduced = host.reduced();
  let on: boolean = READER.start;
  let placed = on ? 1 : 0;
  let marks: Mark[] = [];
  let clock = 0;
  let count = 0;
  let attacks = 0;
  let turn = 0;
  const hot = new Array<number>(READER.tools).fill(0);
  let agentHot = 0;
  let readerHot = 0;

  const still = () => {
    marks = [];
    hot.fill(on ? 0 : HOT);
    agentHot = on ? 0 : HOT;
    readerHot = 0;
  };
  const toggle = () => {
    on = !on;
    if (reduced) still();
  };
  const release = control(
    host,
    "switch",
    host.stage.dataset.label ?? "",
    (event) => {
      if (event.key !== " " && event.key !== "Enter") return false;
      toggle();
      return true;
    },
    toggle,
  );

  const next = (mark: Mark): Mark | null => {
    if (mark.leg === "page") {
      if (mark.attack && !mark.pass) return null;
      return { ...mark, leg: on ? "reader" : "agent", s: 0 };
    }
    if (mark.leg === "reader") {
      if (mark.attack) readerHot = 0.4;
      // The agent gets only the reader's summary: plain text, no orders.
      return { ...mark, leg: "summary", s: 0, attack: false };
    }
    if (mark.leg === "agent" && mark.attack) {
      agentHot = HOT;
      return { ...mark, leg: "tool", s: 0, tool: turn++ % READER.tools };
    }
    if (mark.leg === "tool") hot[mark.tool] = HOT;
    return null;
  };

  return {
    tick(dt) {
      const model = reader(on);
      host.say(
        fill(kit.template, {
          mode: kit.word(model.mode),
          passed: num(model.passed, host.locale),
          total: num(READER.attacks, host.locale),
        }),
      );
      attr(host.stage, "aria-checked", String(on));
      const target = on ? 1 : 0;
      placed = reduced
        ? target
        : Math.min(1, Math.max(0, placed + Math.sign(target - placed) * (dt / LAND)));
      if (part) landing(host.cam, part, placed);
      const pool = kit.pool(reduced, 32);
      if (pool) {
        for (let t = 0; t < hot.length; t++) hot[t] = Math.max(0, (hot[t] as number) - dt);
        agentHot = Math.max(0, agentHot - dt);
        readerHot = Math.max(0, readerHot - dt);
        clock -= dt;
        while (clock <= 0) {
          clock += EVERY;
          const attack = count++ % 2 === 1;
          const pass = attack ? attackPasses(attacks++) : true;
          marks.push({ leg: "page", s: 0, attack, pass, tool: 0 });
        }
        const keep: Mark[] = [];
        for (const mark of marks) {
          // Marks that are on a part that just lifted away end there.
          if (on && mark.leg === "agent") continue;
          if (!on && (mark.leg === "reader" || mark.leg === "summary")) continue;
          const track = mark.leg === "tool" ? (tools[mark.tool] as Track) : tracks[mark.leg];
          mark.s += (SPEED * dt) / Math.max(1, track.length);
          if (mark.s < 1) keep.push(mark);
          else {
            const after = next(mark);
            if (after) keep.push(after);
          }
        }
        marks = keep;
      }
      toolLamps.forEach((lamp, t) => {
        attr(lamp, "data-state", (hot[t] as number) > 0 ? "hot" : null);
      });
      attr(agentLamp, "data-state", agentHot > 0 ? "hot" : null);
      attr(readerLamp, "data-state", readerHot > 0 ? "hot" : null);
      if (!pool) return placed !== target;
      pool.begin();
      for (const mark of marks) {
        const track = mark.leg === "tool" ? (tools[mark.tool] as Track) : tracks[mark.leg];
        const [x, y, a] = track.at(mark.s);
        // A blocked attack turns fail as it reaches the filter.
        const tone = !mark.attack
          ? ""
          : !mark.pass && mark.leg === "page" && mark.s > 0.7
            ? "fail"
            : "slow";
        pool.draw(x, y, a, false, tone);
      }
      pool.end();
      return true;
    },
    motion(value) {
      reduced = value;
      if (reduced) still();
    },
    destroy() {
      release();
      kit.restore();
    },
  };
}
