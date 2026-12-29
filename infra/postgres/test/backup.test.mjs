import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readdirSync, readFileSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";

const bin = new URL("../bin/", import.meta.url);
const scripts = readdirSync(bin);

test("every backup program is an executable script with a shell header", () => {
  assert.ok(scripts.length >= 10);
  for (const name of scripts) {
    const file = new URL(name, bin);
    const text = readFileSync(file, "utf8");
    assert.match(text, /^#!\/(?:usr\/bin\/env bash|bin\/sh)\n/, name);
    assert.ok(statSync(file).mode & 0o111, `${name} is executable`);
    const shell = text.startsWith("#!/bin/sh") ? "sh" : "bash";
    const syntax = spawnSync(shell, ["-n", fileURLToPath(file)], { encoding: "utf8" });
    assert.equal(syntax.status, 0, `${name}: ${syntax.stderr}`);
    assert.doesNotMatch(text, /set -x|echo "\$\w*(?:PASSWORD|SECRET)/, name);
  }
});

test("retention stays 30 days, as the privacy notice says", () => {
  const library = readFileSync(new URL("cogore-backup-lib", bin), "utf8");
  assert.match(library, /BACKUP_RETENTION_DAYS="\$\{BACKUP_RETENTION_DAYS:-30\}"/);
  const compose = readFileSync(
    new URL("../../compose/docker-compose.prod.yml", import.meta.url),
    "utf8",
  );
  assert.match(compose, /BACKUP_RETENTION_DAYS: '30'/);
});

test("a backup alert uses the email Worker protocol: signature, sender and fields", async () => {
  const { allowedSenders, parseMessage, sign } = await import("../../cloudflare/email/send.mjs");
  // The secret of the Worker tests (infra/cloudflare/email/worker.test.mjs).
  const secret = "k".repeat(43);
  const directory = mkdtempSync(path.join(tmpdir(), "cogore-alert-test-"));
  const body = path.join(directory, "body.json");
  const env = {
    PATH: process.env.PATH,
    BACKUP_S3_ENDPOINT: "https://s3.example.test",
    BACKUP_S3_ACCESS_KEY_ID: "test",
    BACKUP_S3_SECRET_ACCESS_KEY: "test",
    BACKUP_BUCKET: "cogore-backups",
  };
  const bash = (script, ...args) => {
    const result = spawnSync(
      "bash",
      ["-c", `source "$1"; shift; ${script}`, "bash", fileURLToPath(new URL("cogore-backup-lib", bin)), ...args],
      { encoding: "utf8", env },
    );
    assert.equal(result.status, 0, result.stderr);
    return result.stdout.trim();
  };
  try {
    // The Worker test vector: the empty object at time 100.
    const empty = path.join(directory, "empty.json");
    bash(`printf '{}' >"$1"`, empty);
    assert.equal(`v1=${bash('worker_signature "$1" 100 "$2"', secret, empty)}`, await sign(secret, "100", "{}"));
    const text = 'The dump failed.\nHost: "db" \\ tab\there';
    bash('worker_message abcdefghijklmnopqrstuvwx "$2" "$3" "$4" >"$1"', body, "contact@cogore.com", "[cogore prod] Backup failure: dump", text);
    const raw = readFileSync(body, "utf8");
    const signature = bash('worker_signature "$1" 1700000000 "$2"', secret, body);
    assert.equal(`v1=${signature}`, await sign(secret, "1700000000", raw));
    const message = parseMessage(raw, allowedSenders("play@mail.cogore.com"));
    assert.equal(typeof message, "object", `the Worker refuses the message: ${message}`);
    assert.equal(message.input.to, "contact@cogore.com");
    assert.equal(message.id, "abcdefghijklmnopqrstuvwx");
    assert.deepEqual(JSON.parse(raw).from, { email: "play@mail.cogore.com", name: "Cogore backup" });
    assert.equal(JSON.parse(raw).text, text.replace("\t", " "));
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

// Docker, about 3 minutes: COGORE_BACKUP_E2E=1 node --test infra/postgres/test/backup.test.mjs
test("backup, restore drill and point-in-time restore work end to end", {
  skip: process.env.COGORE_BACKUP_E2E !== "1",
  timeout: 15 * 60_000,
}, () => {
  const result = spawnSync("sh", [fileURLToPath(new URL("backup-drill.sh", import.meta.url))], {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
  });
  assert.equal(result.status, 0, `${result.stdout}\n${result.stderr}`);
  assert.match(result.stdout, /Backup drill test passed/);
});
