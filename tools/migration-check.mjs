import { execFile } from "node:child_process";
import { createHash } from "node:crypto";
import { lstat, readdir, readFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { promisify } from "node:util";

const execute = promisify(execFile);
const directory = "crates/db/migrations";
const lockFile = "crates/db/migrations.lock.json";
const sqlName = /^([1-9][0-9]*)_[a-z0-9]+(?:_[a-z0-9]+)*\.sql$/;
const newName = /^([1-9][0-9]*)_b[23]_[a-z0-9]+(?:_[a-z0-9]+)*\.sql$/;
const digest = (bytes) => createHash("sha256").update(bytes).digest("hex");

function lockedFiles(lock) {
  if (
    lock?.schema !== 1 ||
    Object.keys(lock).sort().join() !== "files,schema" ||
    !Array.isArray(lock.files) ||
    !lock.files.length
  )
    throw new Error("The migration lock is invalid.");
  const files = new Map();
  for (const row of lock.files) {
    if (
      !row ||
      Object.keys(row).sort().join() !== "file,sha256" ||
      typeof row.file !== "string" ||
      !sqlName.test(row.file) ||
      !/^[a-f0-9]{64}$/.test(row.sha256) ||
      files.has(row.file)
    )
      throw new Error("The migration lock has an invalid or repeated file.");
    files.set(row.file, row.sha256);
  }
  return files;
}

/** Check bytes and append order. No SQL is executed and no file is changed. */
export function checkMigrationRecords(lock, current, prior = new Map(), priorLock) {
  const locked = lockedFiles(lock);
  const failures = [];
  const versions = new Map();
  let boundary = 0n;
  for (const [name, expected] of locked) {
    if (current.get(name) !== expected)
      failures.push(`Fixed migration changed or missing: ${name}`);
    boundary = BigInt(sqlName.exec(name)[1]) > boundary ? BigInt(sqlName.exec(name)[1]) : boundary;
  }
  if (priorLock) {
    for (const [name, expected] of lockedFiles(priorLock))
      if (locked.get(name) !== expected) failures.push(`Fixed migration lock changed: ${name}`);
  }
  let priorBoundary = 0n;
  for (const [name, expected] of prior) {
    if (current.get(name) !== expected)
      failures.push(`Existing migration changed or missing: ${name}`);
    const match = sqlName.exec(name);
    if (match && BigInt(match[1]) > priorBoundary) priorBoundary = BigInt(match[1]);
  }
  for (const [name, hash] of current) {
    const match = sqlName.exec(name);
    if (!match || !/^[a-f0-9]{64}$/.test(hash)) {
      failures.push(`Invalid migration record: ${name}`);
      continue;
    }
    const version = BigInt(match[1]);
    if (version > 9_223_372_036_854_775_807n)
      failures.push(`Migration version exceeds i64: ${name}`);
    if (versions.has(version)) failures.push(`Repeated migration version: ${name}`);
    versions.set(version, name);
    if (!locked.has(name) && (!newName.test(name) || version <= boundary))
      failures.push(`New migration must append a b2_ or b3_ file: ${name}`);
    // A later lock update cannot hide a newly added file from the Git base check.
    if (prior.size && !prior.has(name) && (!newName.test(name) || version <= priorBoundary))
      failures.push(`Migration added since the base must append a b2_ or b3_ file: ${name}`);
  }
  return {
    fixed: locked.size,
    added: [...current.keys()].filter((name) => !locked.has(name)).length,
    failures,
  };
}

async function git(root, args, encoding = "utf8") {
  const { stdout } = await execute("git", args, {
    cwd: root,
    encoding,
    maxBuffer: 16 * 1024 * 1024,
  });
  return stdout;
}

export async function checkMigrations(root, base = "HEAD") {
  for (const relative of ["crates", "crates/db", directory])
    if (!(await lstat(path.join(root, relative))).isDirectory())
      throw new Error(`Migration paths must use regular directories: ${relative}`);
  if (!(await lstat(path.join(root, lockFile))).isFile())
    throw new Error("The migration lock must be a regular file.");
  const lock = JSON.parse(await readFile(path.join(root, lockFile), "utf8"));
  lockedFiles(lock);
  const current = new Map();
  for (const name of await readdir(path.join(root, directory))) {
    const file = path.join(root, directory, name);
    const info = await lstat(file);
    if (!info.isFile() || !name.endsWith(".sql"))
      throw new Error(`Migration directory must contain regular SQL files: ${name}`);
    current.set(name, digest(await readFile(file)));
  }
  if (base !== "HEAD" && !/^[a-f0-9]{40,64}$/.test(base))
    throw new Error("The migration base must be HEAD or a full Git commit ID.");
  const repo = (await git(root, ["rev-parse", "--show-toplevel"])).trim();
  if (path.resolve(repo) !== path.resolve(root))
    throw new Error("Run the migration check from the project root.");
  const commit = (await git(root, ["rev-parse", "--verify", `${base}^{commit}`])).trim();
  const entries = (
    await git(root, ["ls-tree", "-r", "--name-only", "-z", commit, "--", directory, lockFile])
  )
    .split("\0")
    .filter(Boolean);
  const prior = new Map();
  let priorLock;
  for (const name of entries) {
    const bytes = await git(root, ["show", `${commit}:${name}`], null);
    if (name === lockFile) priorLock = JSON.parse(bytes.toString("utf8"));
    else if (name.endsWith(".sql")) prior.set(path.basename(name), digest(bytes));
  }
  return checkMigrationRecords(lock, current, prior, priorLock);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const args = process.argv.slice(2);
  if (args.length > 1 || (args[0] && args[0] !== "--release" && !args[0].startsWith("--base=")))
    throw new Error("Use migration-check.mjs with an optional --base=commit or --release.");
  const release = args[0] === "--release";
  const result = await checkMigrations(process.cwd(), release ? undefined : args[0]?.slice(7));
  // Production compares the bytes of each migration that it ran. The lock keeps them.
  if (release && result.added)
    result.failures.push(
      `${result.added} migrations are not in ${lockFile}. Run "node tools/migration-lock.mjs" and commit.`,
    );
  console.log(
    `${result.fixed} fixed migrations; ${result.added} appended migrations; ${result.failures.length} failures.`,
  );
  if (result.failures.length) {
    console.error(result.failures.join("\n"));
    process.exitCode = 1;
  }
}
