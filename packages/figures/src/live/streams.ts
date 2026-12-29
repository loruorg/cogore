import { TOP } from "../figures/layouts";
import { fill, latency, num } from "../models/format";
import { STREAMS_LAYOUT as L, laneAt, ONE_LANE, STREAMS, streams } from "../models/streams";
import { attr, type Controller, flag, type Host, Runs, slider, stageKit, type Track } from "./core";

/** Screen seconds of one round trip, and the hold after a page. */
const RTT = 0.5;
const HOLD = 1.4;
const GAP = 0.03;

type Phase = "open" | "load" | "hold";

/**
 * A page load. First each connection opens: marks go back and forth for each handshake round
 * trip, then the lane turns copper. HTTP/1.1 then sends one request at a time on each of six
 * lanes, five rounds; HTTP/2 and HTTP/3 send all 30 at once as streams on one lane. Each answer
 * lights a file cell. Arrow keys or a drag change the protocol.
 */
export default function streamsLive(host: Host): Controller {
  const kit = stageKit(host, TOP);
  const lanes = Array.from({ length: STREAMS.lanes }, (_, k) =>
    host.find<SVGPathElement>(`[data-conn="${k}"]`),
  );
  const lamps = Array.from({ length: STREAMS.lanes }, (_, k) =>
    host.all<SVGPathElement>(`[data-open="${k}"]`),
  );
  const files = Array.from({ length: STREAMS.files }, (_, i) =>
    host.find<SVGPathElement>(`[data-file="${i}"]`),
  );
  const tracks: Track[] = Array.from({ length: STREAMS.lanes }, (_, k) =>
    kit.track([
      [L.duct.x0, laneAt(k)],
      [L.duct.x1, laneAt(k)],
    ]),
  );
  const speed = (tracks[0]?.length ?? 100) / (RTT / 2);
  let reduced = host.reduced();
  let index: number = STREAMS.start;
  let phase: Phase = "hold";
  let clock = 0;
  const open: boolean[] = [];
  let got: number = STREAMS.files;
  let opened = 0;
  const runs = new Runs();

  const used = (k: number) => {
    const model = streams(index);
    return model.connections === 1 ? k === ONE_LANE : k < model.connections;
  };
  const end = () => {
    runs.clear();
    for (let k = 0; k < STREAMS.lanes; k++) open[k] = used(k);
    got = STREAMS.files;
    phase = "hold";
    clock = 0;
  };
  end();

  const trip = (k: number, back: () => void, tone = "") => {
    const track = tracks[k];
    if (!track) return;
    runs.add({
      track,
      s: 0,
      back: false,
      speed,
      tone,
      done: () => runs.add({ track, s: 0, back: true, speed, tone, done: back }),
    });
  };

  const handshake = (k: number, left: number) => {
    if (left <= 0) {
      open[k] = true;
      opened += 1;
      return;
    }
    trip(k, () => handshake(k, left - 1), "slow");
  };

  const load = () => {
    const model = streams(index);
    if (model.connections === 1) {
      for (let i = 0; i < STREAMS.files; i++) {
        const track = tracks[ONE_LANE];
        if (!track) continue;
        runs.add({
          track,
          s: 0,
          back: false,
          speed,
          delay: i * GAP,
          done: () =>
            runs.add({
              track,
              s: 0,
              back: true,
              speed,
              delay: i * GAP * 0.2,
              done: () => {
                got += 1;
              },
            }),
        });
      }
      return;
    }
    // One request at a time on each connection.
    const next = (k: number, left: number) => {
      if (left <= 0) return;
      trip(k, () => {
        got += 1;
        next(k, left - 1);
      });
    };
    for (let k = 0; k < model.connections; k++)
      next(k, Math.ceil(STREAMS.files / model.connections));
  };

  const control = slider(host, {
    label: host.stage.dataset.label ?? "",
    min: 0,
    max: STREAMS.protocols.length - 1,
    step: 1,
    value: index,
    text: (value) => streams(value).name,
    change: (value) => {
      index = value;
      if (reduced) end();
      else {
        end();
        clock = HOLD;
      }
    },
  });

  return {
    tick(dt) {
      const model = streams(index);
      host.say(
        fill(kit.template, {
          protocol: model.name,
          connections: num(model.connections, host.locale),
          trips: num(model.trips, host.locale),
          time: latency(model.ms, host.locale),
        }),
      );
      if (reduced) end();
      lanes.forEach((lane, k) => {
        attr(lane, "class", open[k] ? "tr" : "tr lane-off");
        for (const lamp of lamps[k] ?? []) attr(lamp, "data-state", open[k] ? null : "idle");
      });
      files.forEach((cell, i) => {
        flag(cell, i < got);
      });
      const pool = kit.pool(reduced, 48);
      if (!pool) return false;
      clock += dt;
      if (phase === "hold" && clock >= HOLD) {
        open.fill(false);
        got = 0;
        opened = 0;
        phase = "open";
        clock = 0;
        for (let k = 0; k < STREAMS.lanes; k++) if (used(k)) handshake(k, model.handshake);
      } else if (phase === "open" && opened >= model.connections) {
        phase = "load";
        load();
      } else if (phase === "load" && got >= STREAMS.files && !runs.items.length) {
        phase = "hold";
        clock = 0;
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
      control.release();
      kit.restore();
    },
  };
}
