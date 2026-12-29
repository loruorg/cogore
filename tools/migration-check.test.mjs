import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdir, mkdtemp, rm, symlink, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { checkMigrationRecords, checkMigrations } from "./migration-check.mjs";

const hash = (value) => createHash("sha256").update(value).digest("hex");
const first = "202610030001_core.sql";
const last = "202610050034_b3_notice_retention.sql";
const next = "202610050035_b3_next_task.sql";
const current = () =>
  new Map([
    [first, hash("core")],
    [last, hash("retention")],
  ]);
const lock = (files = current()) => ({
  schema: 1,
  files: [...files].map(([file, sha256]) => ({ file, sha256 })),
});

test("existing exact migrations pass and a named later file can append", () => {
  assert.deepEqual(checkMigrationRecords(lock(), current()), { fixed: 2, added: 0, failures: [] });
  for (const name of [next, "202610050036_b2_security_fix.sql"]) {
    const files = current().set(name, hash("new additive SQL"));
    assert.deepEqual(checkMigrationRecords(lock(), files, current(), lock()).failures, []);
  }
});

test("changed, deleted and renamed fixed files fail without a database", () => {
  for (const change of [
    (files) => files.set(first, hash("edited old SQL")),
    (files) => files.delete(first),
    (files) => {
      files.set("202610030001_renamed.sql", files.get(first));
      files.delete(first);
    },
  ]) {
    const files = current();
    change(files);
    assert.match(
      checkMigrationRecords(lock(), files).failures.join(),
      /Fixed migration changed or missing/,
    );
  }
});

test("new files need a unique later SQLx version and batch name", () => {
  for (const name of [
    "202610050035_new_task.sql",
    "202610050035_b4_next_task.sql",
    "202610030025_b3_earlier_task.sql",
    "202610050034_b3_duplicate_version.sql",
    "0202610050035_b3_leading_zero.sql",
    "9223372036854775808_b3_too_large.sql",
    "../202610050035_b3_escape.sql",
  ])
    assert.ok(
      checkMigrationRecords(lock(), current().set(name, hash("new"))).failures.length,
      name,
    );
});

test("a lock edit cannot permit old SQL edits or remove old pins", () => {
  const changed = current().set(first, hash("changed"));
  const result = checkMigrationRecords(lock(changed), changed, current(), lock());
  assert.match(result.failures.join(), /Existing migration changed/);
  assert.match(result.failures.join(), /Fixed migration lock changed/);
  const removed = current();
  removed.delete(first);
  assert.match(
    checkMigrationRecords(lock(removed), current(), current(), lock()).failures.join(),
    /Fixed migration lock changed/,
  );
});

test("Git base protects a prior appended migration that was not in the lock", () => {
  const prior = current().set(next, hash("accepted SQL"));
  const changed = new Map(prior).set(next, hash("changed SQL"));
  assert.match(
    checkMigrationRecords(lock(), changed, prior, lock()).failures.join(),
    /Existing migration changed/,
  );
  const removed = new Map(prior);
  removed.delete(next);
  assert.match(
    checkMigrationRecords(lock(), removed, prior, lock()).failures.join(),
    /Existing migration changed/,
  );
});

test("a new lock row cannot hide invalid new naming or an inserted old version", () => {
  for (const name of ["202610050035_unscoped.sql", "202610030025_b3_inserted.sql"]) {
    const files = current().set(name, hash("new"));
    assert.match(
      checkMigrationRecords(lock(files), files, current(), lock()).failures.join(),
      /added since the base must append/,
    );
  }
  const files = current().set(next, hash("new"));
  assert.deepEqual(checkMigrationRecords(lock(files), files, current(), lock()).failures, []);
});

test("malformed and empty lock records fail closed", () => {
  for (const value of [
    null,
    { schema: 1, files: [] },
    { ...lock(), schema: 2 },
    { ...lock(), extra: true },
    { schema: 1, files: [...lock().files, lock().files[0]] },
    { schema: 1, files: [{ file: first, sha256: "not-a-hash" }] },
    { schema: 1, files: [{ ...lock().files[0], extra: true }] },
  ])
    assert.throws(() => checkMigrationRecords(value, current()), /migration lock/);
});

test("filesystem checks reject linked or non-SQL inputs before Git or SQL access", async (t) => {
  const root = await mkdtemp(path.join(os.tmpdir(), "cogore-migration-check-"));
  t.after(() => rm(root, { recursive: true, force: true }));
  const folder = path.join(root, "crates/db/migrations");
  await mkdir(folder, { recursive: true });
  await writeFile(path.join(root, "crates/db/migrations.lock.json"), JSON.stringify(lock()));
  await writeFile(path.join(folder, first), "core");
  await writeFile(path.join(folder, last), "retention");
  const linked = path.join(folder, next);
  await symlink(path.join(folder, first), linked);
  await assert.rejects(checkMigrations(root), /regular SQL files/);
  await rm(linked);
  const unexpected = path.join(folder, "notes.txt");
  await writeFile(unexpected, "not SQL");
  await assert.rejects(checkMigrations(root), /regular SQL files/);
  await rm(unexpected);
  await assert.rejects(checkMigrations(root, "--other-option"), /full Git commit ID/);
  const lockPath = path.join(root, "crates/db/migrations.lock.json");
  await rm(lockPath);
  await symlink(path.join(folder, first), lockPath);
  await assert.rejects(checkMigrations(root), /regular file/);
});

test("linked ancestor directories cannot redirect the migration check outside the project", async (t) => {
  const target = await mkdtemp(path.join(os.tmpdir(), "cogore-migration-target-"));
  t.after(() => rm(target, { recursive: true, force: true }));
  for (const relative of ["crates", "crates/db", "crates/db/migrations"]) {
    const root = await mkdtemp(path.join(os.tmpdir(), "cogore-migration-ancestor-"));
    t.after(() => rm(root, { recursive: true, force: true }));
    const linked = path.join(root, relative);
    await mkdir(path.dirname(linked), { recursive: true });
    await symlink(target, linked);
    await assert.rejects(checkMigrations(root), /must use regular directories/);
  }
});
