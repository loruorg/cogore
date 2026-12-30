/** Add new migrations to the lock before their first release. A locked file never changes. */
import { createHash } from "node:crypto";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";

const folder = "crates/db/migrations";
const lockFile = "crates/db/migrations.lock.json";
const lock = JSON.parse(readFileSync(lockFile, "utf8"));
const known = new Set(lock.files.map((row) => row.file));
for (const file of readdirSync(folder).sort()) {
  if (known.has(file)) continue;
  const sha256 = createHash("sha256")
    .update(readFileSync(`${folder}/${file}`))
    .digest("hex");
  lock.files.push({ file, sha256 });
  console.log(`Locked ${file}`);
}
writeFileSync(lockFile, `${JSON.stringify(lock, null, 2)}\n`);
