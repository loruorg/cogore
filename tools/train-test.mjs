import { strict as assert } from "node:assert";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
const dir = resolve(root, process.env.COGORE_WEB_PUBLIC_DIR ?? "apps/web/public", "packs/train-v1");
const path = resolve(dir, "lessons.txt");
const corpus = readFileSync(path);
// Version 1 links depend on both the corpus bytes and the exact training schedule.
assert.equal(
  createHash("sha256").update(corpus).digest("hex"),
  "b72b2841131383c88e82fa2da498bb2c7db65a74e7f34ab88fa821aa44b78650",
  "The lesson split changed. Preserve the previous corpus for existing replay codes.",
);
const example = JSON.parse(
  readFileSync(resolve(root, "apps/web/src/features/train/example.json"), "utf8"),
);
const binary = readFileSync(resolve(dir, "model.wasm"));
const toolchain = process.env.COGORE_RUST_TOOLCHAIN;
const bits = (x) => new Uint32Array(Float32Array.of(x).buffer)[0];
for (const [index, config] of [
  [32, 2, 2, 32, 8, 0.008, 5, 0.1, 42],
  [64, 1, 4, 16, 4, 0.002, 0, 0, 1],
  [96, 3, 1, 64, 16, 0.04, 20, 0.3, 4294967295],
].entries()) {
  const {
    instance: { exports: m },
  } = await WebAssembly.instantiate(binary);
  function write(bytes) {
    const ptr = m.reserve(bytes.length);
    new Uint8Array(m.memory.buffer, ptr, bytes.length).set(bytes);
  }
  write(corpus);
  const total = m.init(...config);
  assert(total > 0);
  if (index === 0) {
    write(Buffer.from("the "));
    const start = m.sample(0.65, 37, 60);
    assert.equal(Buffer.from(m.memory.buffer, start, 60).toString(), example.initial);
  }
  const steps = process.argv.includes("--full") ? total : Math.min(total, 13);
  const start = performance.now();
  let loss = 0;
  let mean = 0;
  const points = [];
  const stride = Math.ceil(total / 240);
  for (let i = 0; i < steps; i++) {
    loss = m.advance();
    mean += (loss - mean) / Math.min(i + 1, stride);
    if (i === 0 || (i + 1) % stride === 0 || i + 1 === total)
      points.push([Number(((i + 1) / total).toFixed(5)), Number(mean.toFixed(4))]);
    if (i === 2) {
      write(Buffer.from("test "));
      m.sample(0.8, 42, 10);
    }
  }
  const elapsed = performance.now() - start;
  const actual = [loss, m.norm(), m.rate(), m.validate()].map(bits);
  write(Buffer.from("the "));
  const ptr = m.sample(0.65, 37, 60);
  const sample = Buffer.from(m.memory.buffer, ptr, 60).toString();
  if (index === 0) {
    assert.deepEqual(points, example.curve.slice(0, points.length));
    if (steps === total) {
      assert.equal(actual[3], bits(example.score));
      assert.equal(`the ${sample}`, example.sample);
    }
  }
  const args = [
    ...(toolchain ? [`+${toolchain}`] : []),
    "run",
    "--release",
    "--locked",
    "-q",
    "-p",
    "cogore-tinylm",
    "--example",
    "run",
    "--",
    path,
    ...config.map(String),
    String(steps),
  ];
  const native = execFileSync("cargo", args, { cwd: root, encoding: "utf8" }).trimEnd();
  assert.deepEqual(actual, native.split(" ").slice(0, 4).map(Number));
  assert(native.endsWith(` the ${sample.trimEnd()}`));
  console.log(steps, "of", total, "steps in", Math.round(elapsed), "ms", native);
}
