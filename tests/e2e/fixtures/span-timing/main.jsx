import { createElement } from "react";
import { createRoot } from "react-dom/client";
import { BoardControls } from "../../../../apps/web/src/features/board/Board";
import { createDocument } from "../../../../packages/board/src/doc/document";
import { BoardModel } from "../../../../packages/board/src/model/board";
import { PULSE_FLOATS, Traffic } from "../../../../packages/board/src/render/traffic";
import nativePacket from "../../../../packages/schema/generated/visual-packet.fixture.json";
import { readFrame } from "../../../../packages/sim/src/packet";
import { oxblood, whiteMask } from "../../../../packages/ui/src/themes";
import "../../../../packages/ui/src/tokens.css";
import { timingPacket } from "./packet";

const parameters = new URLSearchParams(location.search);
if (parameters.has("canvas"))
  Object.defineProperty(HTMLCanvasElement.prototype, "transferControlToOffscreen", {
    value: undefined,
  });
if (parameters.has("canvas")) {
  const get = HTMLCanvasElement.prototype.getContext;
  HTMLCanvasElement.prototype.getContext = function (kind, ...args) {
    return kind.startsWith("webgl") ? null : get.call(this, kind, ...args);
  };
}
const theme = parameters.get("theme") === "light" ? whiteMask : oxblood;
for (const [name, color] of Object.entries(theme.colors))
  document.documentElement.style.setProperty(`--${name}`, color);
document.documentElement.style.colorScheme = theme.appearance;
const snapshot = {
  schema: 1,
  catalogVersion: "1",
  priceTable: "2026-10",
  zones: [],
  parts: [0, 1, 2, 3].map((index) => ({
    id: `p${index}`,
    type: "svc.api.fast",
    x: index % 2 ? 304 : 0,
    y: index < 2 ? 0 : 144,
    parent: null,
    locked: false,
    props: {},
  })),
  connections: [0, 1, 2].map((index) => ({
    id: index === 2 ? "replication" : index ? "dram" : "l1",
    from: { node: `p${(index % 2) * 2}`, port: "out" },
    to: { node: `p${(index % 2) * 2 + 1}`, port: "in" },
    bandwidth: "auto",
    latency: "auto",
    protocol: "http2",
    dir: "both",
    cut: false,
    tls: true,
    loss: 0,
    timeoutMs: 10000,
    retries: 0,
    backoff: { kind: "exponential", baseMs: 100, maxMs: 30000 },
    jitter: 0.2,
    pool: { maxConnections: 6, idleTimeoutMs: 30000, keepAlive: true },
  })),
};
const model = new BoardModel(createDocument(snapshot), new Map());
const root = createRoot(document.querySelector("#app"));
let span,
  reader,
  traffic,
  running = false,
  speed = 1,
  epoch = 0,
  returned = 0;
let source;
const canvasPhases = [];
const stroke = CanvasRenderingContext2D.prototype.stroke;
CanvasRenderingContext2D.prototype.stroke = function (...args) {
  if (this.lineDashOffset < 0) {
    canvasPhases.push(this.lineDashOffset);
    if (canvasPhases.length > 2) canvasPhases.shift();
  }
  return stroke.apply(this, args);
};
const savedIngest = Traffic.prototype.ingest;
Traffic.prototype.ingest = function (...args) {
  savedIngest.apply(this, args);
  traffic = this;
};
const render = () =>
  root.render(
    createElement(BoardControls, {
      model,
      save: async () => {},
      title: "Span timing",
      trafficSource: source,
      span,
      running,
      speed,
    }),
  );
const tick = () => new Promise((resolve) => requestAnimationFrame(resolve));
const redraw = () => {
  model.camera.value = { ...model.camera.peek() };
};
const read = () => ({
  durations: Array.from({ length: traffic.count }, (_, i) => traffic.data[i * PULSE_FLOATS + 2]),
  starts: Array.from({ length: traffic.count }, (_, i) => traffic.data[i * PULSE_FLOATS + 1]),
  streamDurations: [traffic.streamData[3], traffic.streamData[7]],
  traceLengths: [traffic.traces.data[2], traffic.traces.data[6]],
  canvasPhases: [...canvasPhases],
  now: traffic.now,
  returned,
  speed: traffic.speed,
});
window.spanFixture = {
  async configure(nextSpan, streams = false, version = 2, native = false) {
    span = nextSpan;
    running = false;
    speed = 1;
    reader = undefined;
    source = {
      onFrame(callback) {
        reader = callback;
        return () => {
          reader = undefined;
        };
      },
    };
    render();
    for (let i = 0; !reader && i < 120; i++) await tick();
    if (!reader) throw Error("The board did not subscribe.");
    const packet = native
      ? readFrame(Uint8Array.from(nativePacket.bytes).buffer, nativePacket.layout)
      : timingPacket(++epoch, streams, version);
    reader(
      packet,
      native ? nativePacket.layout : { epoch, revision: 1, connectionIds: ["l1", "dram"] },
    );
    structuredClone(packet.buffer, { transfer: [packet.buffer] });
    if (packet.buffer.byteLength !== 0) throw Error("The borrowed frame did not return.");
    returned++;
    traffic.now = native ? 700 : 200;
    redraw();
    await tick();
    return read();
  },
  read,
  async control(nextRunning, nextSpeed = 1) {
    running = nextRunning;
    speed = nextSpeed;
    render();
    for (
      let i = 0;
      i < 120 && (traffic.running !== nextRunning || traffic.speed !== nextSpeed);
      i++
    )
      await tick();
    if (traffic.running !== nextRunning || traffic.speed !== nextSpeed)
      throw Error("The transport control did not apply.");
    await tick();
    await tick();
    return read();
  },
  async seek(now) {
    traffic.now = now;
    redraw();
    await tick();
  },
};
render();
