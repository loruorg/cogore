import { type Command, type Config, fields, type Notice, type Point, plan } from "./game";
import { type Sample, vocabulary } from "./vocabulary";

interface Model {
  memory: WebAssembly.Memory;
  reserve(n: number): number;
  init(
    width: number,
    layers: number,
    heads: number,
    context: number,
    batch: number,
    rate: number,
    warmup: number,
    decay: number,
    seed: number,
  ): number;
  advance(): number;
  norm(): number;
  rate(): number;
  validate(): number;
  sample(temp: number, seed: number, length: number): number;
}
const send = (event: Notice) => self.postMessage(event);
const read = async (name: string) => {
  const res = await fetch(`/packs/train-v1/${name}`, { credentials: "omit" });
  if (!res.ok) throw new Error(name);
  return res.arrayBuffer();
};
function put(m: Model, bytes: Uint8Array) {
  const ptr = m.reserve(bytes.length);
  new Uint8Array(m.memory.buffer, ptr, bytes.length).set(bytes);
}
function sample(m: Model, prompt: string, temp: number, seed: number, n: number) {
  put(m, new TextEncoder().encode(prompt));
  const ptr = m.sample(temp, seed, n);
  return new TextDecoder().decode(new Uint8Array(m.memory.buffer, ptr, n));
}
let paused = false;
let trained: { model: Model; recognize: ReturnType<typeof vocabulary> } | undefined;
let resume: (() => void) | undefined;
// Load the two local assets while the learner picks settings. No updates run yet.
const ready = Promise.all([
  read("model.wasm").then((bytes) => WebAssembly.instantiate(bytes)),
  read("lessons.txt"),
]).catch(() => undefined);
let prepared:
  | {
      config: Config;
      sample: Sample;
      recognize: ReturnType<typeof vocabulary>;
    }
  | undefined;

function prepare(m: Model, corpus: ArrayBuffer, c: Config) {
  const previous = prepared;
  if (
    previous &&
    c.seed === previous.config.seed &&
    fields.every((k) => c[k] === previous.config[k])
  )
    return previous;
  put(m, new Uint8Array(corpus));
  const total = m.init(
    c.width,
    c.layers,
    c.heads,
    c.context,
    c.batch,
    c.rate,
    c.warmup,
    c.decay,
    c.seed,
  );
  if (total !== plan(c).steps) throw new Error("Incompatible training module");
  const recognize = vocabulary(new TextDecoder().decode(corpus));
  return { config: c, recognize, sample: recognize(preview(m)) };
}

// Keep the prompt and sampling draw fixed so only the weights change.
const preview = (m: Model) => sample(m, "the ", 0.65, 37, 60);

async function run(c: Config, previewId?: number) {
  const assets = await ready;
  if (!assets) throw new Error("Training assets unavailable");
  const [{ instance }, corpus] = assets;
  const m = instance.exports as unknown as Model;
  const initial = prepare(m, corpus, c);
  if (previewId !== undefined) {
    prepared = initial;
    send({ kind: "preview", sample: initial.sample, id: previewId });
    return;
  }
  prepared = undefined;
  const total = plan(c).steps;
  const { recognize } = initial;
  let line = initial.sample;
  const stride = Math.max(1, Math.ceil(total / 240));
  const interval = Math.max(2, Math.ceil(total / 48));
  let step = 0,
    elapsed = 0,
    mean = 0;
  const pump = () => {
    if (paused) {
      resume = pump;
      return;
    }
    const start = performance.now();
    const points: Point[] = [];
    let diverged = false;
    do {
      const loss = m.advance();
      step++;
      diverged = !Number.isFinite(loss + m.norm()) || loss > 8;
      mean = step === 1 || diverged ? loss : mean + (loss - mean) / Math.min(step, stride);
      if (step <= 6 || step % stride === 0 || step === total || diverged) {
        if (Number.isFinite(mean)) points.push([step / total, mean]);
      }
      if (diverged) break;
      if (step === Math.ceil(interval / 3) || step % interval === 0 || step === total)
        line = recognize(preview(m));
    } while (step < total && step !== 1 && performance.now() - start < 48);
    elapsed += performance.now() - start;
    const tick = {
      step,
      loss: mean,
      norm: m.norm(),
      rate: m.rate(),
      speed: (step * 1000) / Math.max(1, elapsed),
      sample: line,
      points,
    };
    if (diverged) send({ kind: "diverged", tick });
    else if (step === total) {
      send({ kind: "progress", tick });
      const score = m.validate();
      if (Number.isFinite(score)) {
        trained = { model: m, recognize };
        send({ kind: "complete", tick: { ...tick, points: [] }, score });
      } else send({ kind: "diverged", tick: { ...tick, points: [] } });
    } else {
      send({ kind: "progress", tick });
      setTimeout(pump, 0);
    }
  };
  pump();
}
self.onmessage = ({ data }: MessageEvent<Command>) => {
  switch (data.kind) {
    case "preview":
    case "start":
      void run(data.config, data.kind === "preview" ? data.id : undefined).catch(() =>
        send({ kind: "error" }),
      );
      break;
    case "pause":
      paused = true;
      break;
    case "resume": {
      paused = false;
      const next = resume;
      resume = undefined;
      next?.();
      break;
    }
    case "write":
      if (trained)
        send({
          kind: "text",
          sample: trained.recognize(
            sample(trained.model, data.prompt, data.temp, data.seed, 160),
            data.prompt,
          ),
        });
  }
};
