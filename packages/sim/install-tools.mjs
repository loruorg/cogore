import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../../", import.meta.url));
const { binaryen } = JSON.parse(readFileSync(new URL("./toolchain.json", import.meta.url), "utf8"));
const asset = binaryen.assets[`${process.platform}-${process.arch}`];
if (!asset)
  throw new Error(`Binaryen has no pinned asset for ${process.platform}-${process.arch}.`);
const tools = resolve(root, ".local/tools");
const executable = resolve(tools, `binaryen-version_${binaryen.version}/bin/wasm-opt`);
mkdirSync(tools, { recursive: true });
if (!existsSync(executable)) {
  const url = `https://github.com/WebAssembly/binaryen/releases/download/version_${binaryen.version}/${asset.file}`;
  const archive = resolve(tools, asset.file);
  const download = spawnSync(
    "curl",
    [
      "--fail",
      "--location",
      "--silent",
      "--show-error",
      "--retry",
      "3",
      "--connect-timeout",
      "30",
      "--max-time",
      "600",
      "--continue-at",
      "-",
      "--output",
      archive,
      url,
    ],
    { stdio: "inherit" },
  );
  if (download.status !== 0) throw new Error("Binaryen download failed.");
  const digest = createHash("sha256").update(readFileSync(archive)).digest("hex");
  if (digest !== asset.sha256) throw new Error("Binaryen SHA256 check failed.");
  const result = spawnSync("tar", ["-xzf", archive, "-C", tools], { stdio: "inherit" });
  if (result.status !== 0) throw new Error("Binaryen extraction failed.");
}
const check = spawnSync(executable, ["--version"], { encoding: "utf8" });
if (check.status !== 0 || !check.stdout.includes(`version ${binaryen.version}`))
  throw new Error("Binaryen version check failed.");
console.log(check.stdout.trim());
