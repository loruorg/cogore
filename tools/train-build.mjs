import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";
import { corpus } from "../packages/study/train-corpus.mjs";

const root = fileURLToPath(new URL("../", import.meta.url));
const output = resolve(
  root,
  process.env.COGORE_WEB_PUBLIC_DIR ?? "apps/web/public",
  "packs/train-v1",
);
const { binaryen } = JSON.parse(readFileSync(resolve(root, "packages/sim/toolchain.json"), "utf8"));
const opt = resolve(root, `.local/tools/binaryen-version_${binaryen.version}/bin/wasm-opt`);
const wasm = resolve(output, "model.wasm");
const target = "wasm32-unknown-unknown";
const toolchain = process.env.COGORE_RUST_TOOLCHAIN;
mkdirSync(output, { recursive: true });
execFileSync(
  "cargo",
  [
    ...(toolchain ? [`+${toolchain}`] : []),
    "build",
    "--locked",
    "--profile",
    "wasm",
    "--target",
    target,
    "-p",
    "cogore-tinylm",
  ],
  { cwd: root, stdio: "inherit", env: { ...process.env, RUSTFLAGS: "-C target-feature=+simd128" } },
);
const input = resolve(
  root,
  process.env.CARGO_TARGET_DIR ?? "target",
  target,
  "wasm/cogore_tinylm.wasm",
);
execFileSync(
  opt,
  [
    input,
    "-O3",
    "--enable-simd",
    "--enable-bulk-memory",
    "--enable-sign-ext",
    "--enable-reference-types",
    "--enable-multivalue",
    "--enable-nontrapping-float-to-int",
    "--strip-producers",
    "-o",
    wasm,
  ],
  { stdio: "inherit" },
);
writeFileSync(resolve(output, "lessons.txt"), corpus());
for (const file of ["lib", "block", "math", "wasm"]) {
  copyFileSync(resolve(root, `crates/tinylm/src/${file}.rs`), resolve(output, `${file}.rs.txt`));
}
for (const [name, max] of [
  ["model.wasm", 90000],
  ["lessons.txt", 160000],
]) {
  const bytes = readFileSync(resolve(output, name));
  const size = gzipSync(bytes, { level: 9 }).byteLength;
  console.log(name, bytes.byteLength, "bytes,", size, "gzip");
  if (size >= max) throw new Error(`Reduce ${name} below ${max} gzip bytes.`);
}
