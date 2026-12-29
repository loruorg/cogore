// biome-ignore-all lint/suspicious/noUndeclaredEnvVars: Local build inputs are explicit.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  lstatSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  realpathSync,
  writeFileSync,
} from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");
export function verifierSources(root) {
  const sources = {};
  for (const name of ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml"]) {
    sources[name] = hash(readFileSync(path.join(root, name)));
  }
  function visit(directory) {
    for (const entry of readdirSync(path.join(root, directory), { withFileTypes: true })) {
      const name = `${directory}/${entry.name}`;
      if (entry.isDirectory()) visit(name);
      else if (entry.isSymbolicLink()) throw Error("Verifier source cannot use a file link.");
      else if (entry.isFile() && /\.(?:rs|json|toml)$/.test(name))
        sources[name] = hash(readFileSync(path.join(root, name)));
    }
  }
  // Include every workspace crate. A local dependency change also changes the verifier.
  visit("crates");
  return Object.fromEntries(Object.entries(sources).sort(([a], [b]) => a.localeCompare(b)));
}
export function buildChallengeVerifier({ root, env = process.env, run = execFileSync }) {
  root = realpathSync(root);
  const before = verifierSources(root);
  const sourceKey = hash(JSON.stringify(before));
  const target = path.join(root, ".local/challenge-verifier-target", sourceKey);
  const output = run(
    "cargo",
    [
      "build",
      "--locked",
      "--message-format=json-render-diagnostics",
      "--target-dir",
      target,
      "-p",
      "cogore-cli",
      "--bin",
      "cogore",
    ],
    {
      cwd: root,
      env: { ...env, CARGO_BUILD_JOBS: "2" },
      encoding: "utf8",
      maxBuffer: 16 * 1024 * 1024,
      stdio: ["ignore", "pipe", "inherit"],
    },
  );
  const messages = String(output)
    .trim()
    .split("\n")
    .map((line) => JSON.parse(line));
  const artifacts = messages.filter(
    (message) =>
      message.reason === "compiler-artifact" &&
      message.target?.name === "cogore" &&
      message.target?.kind?.includes("bin") &&
      realpathSync(message.target.src_path) ===
        realpathSync(path.join(root, "crates/cli/src/main.rs")),
  );
  if (
    artifacts.length !== 1 ||
    !messages.some((message) => message.reason === "build-finished" && message.success === true) ||
    typeof artifacts[0]?.executable !== "string" ||
    !path.isAbsolute(artifacts[0].executable)
  )
    throw Error("Cargo did not return the current CLI executable.");
  const after = verifierSources(root);
  if (JSON.stringify(before) !== JSON.stringify(after))
    throw Error("Verifier source changed during its build.");
  // Cargo can select a target through flags, environment or local config.
  // Its artifact output is the authority for the executable path.
  const binary = realpathSync(artifacts[0].executable);
  if (!binary.startsWith(realpathSync(target) + path.sep) || !lstatSync(binary).isFile())
    throw Error("The CLI artifact must be a regular executable file.");
  const receipt = {
    schema: 1,
    sourceKey,
    target,
    binary,
    binarySha256: hash(readFileSync(binary)),
    sources: after,
  };
  const file = path.join(root, ".local/challenge-page-verifier.json");
  mkdirSync(path.dirname(file), { recursive: true });
  writeFileSync(file, `${JSON.stringify(receipt, null, 2)}\n`);
  return receipt;
}
export function verifyChallengeRelease({ root, pack, input, dated, run = execFileSync }) {
  root = realpathSync(root);
  const receipt = JSON.parse(
    readFileSync(path.join(root, ".local/challenge-page-verifier.json"), "utf8"),
  );
  const sourceKey = hash(JSON.stringify(verifierSources(root)));
  const target = path.join(root, ".local/challenge-verifier-target", sourceKey);
  if (
    receipt.schema !== 1 ||
    receipt.sourceKey !== sourceKey ||
    receipt.target !== target ||
    typeof receipt.binary !== "string" ||
    !path.isAbsolute(receipt.binary) ||
    !realpathSync(receipt.binary).startsWith(realpathSync(target) + path.sep) ||
    !lstatSync(receipt.binary).isFile() ||
    receipt.binarySha256 !== hash(readFileSync(receipt.binary)) ||
    JSON.stringify(receipt.sources) !== JSON.stringify(verifierSources(root))
  )
    throw Error(
      "The page verifier does not match the current Rust source. Run the production build.",
    );
  run(
    receipt.binary,
    [
      "content",
      "page-release-check",
      "--root",
      root,
      "--pack",
      pack,
      "--dated-source",
      dated,
      "--release-input",
      input,
    ],
    { cwd: root, stdio: "pipe", timeout: 60_000 },
  );
}

if (process.argv[1] && pathToFileURL(path.resolve(process.argv[1])).href === import.meta.url) {
  if (process.env.COGORE_CHALLENGE_MODE !== "development" && process.env.PUBLIC_CHALLENGES === "on")
    buildChallengeVerifier({ root: path.resolve(path.dirname(process.argv[1]), "..") });
}
