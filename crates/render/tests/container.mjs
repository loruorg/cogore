// Local proof only. This command does not publish an image or upload an artifact.
import { execFile, spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { promisify } from "node:util";

const root = process.cwd();
const output = path.join(root, ".local/render-font-proof");
await mkdir(output, { recursive: true });
function run(command, args) {
  return new Promise((resolve, reject) => {
    const child = spawn(command, args, { stdio: "inherit" });
    child.once("error", reject);
    child.once("exit", (code) => code === 0 ? resolve() : reject(new Error(`${command} failed: ${code}`)));
  });
}
await run("cargo", [...(process.env.COGORE_TEST_TOOLCHAIN ? [`+${process.env.COGORE_TEST_TOOLCHAIN}`] : []), "run", "--locked", "-p", "cogore-render", "--bin", "font-proof", "--", path.join(output, "native")]);
await run("cargo", [...(process.env.COGORE_TEST_TOOLCHAIN ? [`+${process.env.COGORE_TEST_TOOLCHAIN}`] : []), "run", "--locked", "-p", "cogore-render", "--bin", "card-proof", "--", path.join(output, "native/cards")]);
await run("docker", ["build", "--target", "render-font-test", "--tag", "cogore-render-font-test:local", "--file", "infra/compose/Dockerfile", "."]);
const containerName = `cogore-font-proof-${randomUUID()}`;
try {
  await run("docker", ["run", "--detach", "--name", containerName, "--network=none", "--read-only", "--cap-drop=ALL", "--security-opt=no-new-privileges:true", "--tmpfs", "/tmp:rw,noexec,nosuid,size=16m", "--entrypoint", "sleep", "cogore-render-font-test:local", "infinity"]);
  await run("docker", ["exec", containerName, "font-proof", "/tmp/font-proof"]);
  await run("docker", ["exec", containerName, "card-proof", "/tmp/font-proof/cards"]);
  const folder = path.join(output, "container");
  await mkdir(folder, { recursive: true });
  for (const file of ["en.png", "ru.png", "zh.png", "ja.png", "ko.png", "proof.json"]) {
    const { stdout } = await promisify(execFile)("docker", ["exec", containerName, "cat", `/tmp/font-proof/${file}`], { encoding: "buffer", maxBuffer: 2 * 1024 * 1024 });
    await writeFile(path.join(folder, file), stdout);
  }
  await mkdir(path.join(folder, "cards"), { recursive: true });
  const { stdout } = await promisify(execFile)("docker", ["exec", containerName, "cat", "/tmp/font-proof/cards/proof.json"], { encoding: "buffer", maxBuffer: 2 * 1024 * 1024 });
  await writeFile(path.join(folder, "cards/proof.json"), stdout);
} finally {
  await run("docker", ["rm", "--force", containerName]);
}
const native = JSON.parse(await readFile(path.join(output, "native/proof.json"), "utf8"));
const container = JSON.parse(await readFile(path.join(output, "container/proof.json"), "utf8"));
if (JSON.stringify(native) !== JSON.stringify(container))
  throw new Error("The native and production-runtime card bytes differ.");
const nativeCards = JSON.parse(await readFile(path.join(output, "native/cards/proof.json"), "utf8"));
const containerCards = JSON.parse(await readFile(path.join(output, "container/cards/proof.json"), "utf8"));
if (JSON.stringify(nativeCards) !== JSON.stringify(containerCards))
  throw new Error("Native and production-runtime PNG or WebP card bytes differ.");
console.log("All five font proofs, eight PNG/WebP cards and two profile cards have equal native and production-runtime image hashes.");
