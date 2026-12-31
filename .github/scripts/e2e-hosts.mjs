import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { appendFile, copyFile, mkdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { packBuildFlags } from "../../tools/e2e-batches.mjs";

const directory = ".local/e2e-hosts";
const hosts = ["report", "reminder", "daily", "duel_rewards", "notice"];
const binary = (name) => path.join(directory, `${name}_e2e`);
const hashes = async () => {
  const result = {};
  for (const name of hosts)
    result[name] = createHash("sha256")
      .update(await readFile(binary(name)))
      .digest("hex");
  return result;
};

const proof = path.join(directory, "notice.json");
const record = path.join(directory, "hashes.json");
if (process.argv[2] === "build") {
  const { noticeSourceHashes } = await import("../../tests/e2e/notices.mjs");
  const source = await noticeSourceHashes();
  execFileSync(
    "cargo",
    [
      "build",
      "--locked",
      ...packBuildFlags,
      "-p",
      "cogore-api",
      "--features",
      "integration-tests",
      ...hosts.flatMap((name) => ["--example", `${name}_e2e`]),
    ],
    { stdio: "inherit" },
  );
  assert.deepEqual(await noticeSourceHashes(), source);
  await mkdir(directory, { recursive: true });
  for (const name of hosts)
    await copyFile(path.join("target/debug/examples", `${name}_e2e`), binary(name));
  const built = await hashes();
  await writeFile(record, JSON.stringify(built));
  await writeFile(proof, JSON.stringify({ schema: 1, binary: built.notice, source }));
} else if (process.argv[2] === "verify") {
  const built = await hashes();
  assert.deepEqual(built, JSON.parse(await readFile(record, "utf8")));
  const outputs = [
    `NOTICES_BINARY=${binary("notice")}`,
    `NOTICES_SOURCE_PROOF=${proof}`,
    `DUEL_REWARD_BINARY=${binary("duel_rewards")}`,
  ];
  for (const name of ["daily", "reminder", "report"]) {
    const prefix = name.toUpperCase();
    outputs.push(`${prefix}_HOST_BINARY=${binary(name)}`, `${prefix}_HOST_SHA256=${built[name]}`);
  }
  await appendFile(process.env.GITHUB_ENV, `${outputs.join("\n")}\n`);
} else throw Error("Select build or verify for the browser test servers.");
