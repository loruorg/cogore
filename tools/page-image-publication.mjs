import { createHash, randomUUID } from "node:crypto";
import { mkdir, readFile, rename, rm, writeFile } from "node:fs/promises";
import path from "node:path";

const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");

/** Check all staged files before writes. Publish the complete index last. */
export async function publishPageImageSet(stagedRoot, publicRoot, record) {
  const files = new Map();
  for (const image of Object.values(record.images)) {
    if (!/^\/og\/board\/[a-f0-9]{64}\.png$/.test(image.path))
      throw new Error("The page image path is invalid.");
    const relative = image.path.slice(1);
    const bytes = await readFile(path.join(stagedRoot, relative));
    if (hash(bytes) !== image.sha256) throw new Error("The staged page image hash changed.");
    const destination = path.join(publicRoot, relative);
    try {
      if (!(await readFile(destination)).equals(bytes))
        throw new Error("Immutable page image bytes changed.");
    } catch (error) {
      if (error.code !== "ENOENT") throw error;
    }
    files.set(destination, bytes);
  }
  for (const [destination, bytes] of files) {
    await mkdir(path.dirname(destination), { recursive: true });
    try {
      await writeFile(destination, bytes, { flag: "wx" });
    } catch (error) {
      if (error.code !== "EEXIST" || !(await readFile(destination)).equals(bytes)) throw error;
    }
  }
  const directory = path.join(publicRoot, "og");
  await mkdir(directory, { recursive: true });
  const pending = path.join(directory, `.pages-${randomUUID()}.json`);
  try {
    await writeFile(pending, `${JSON.stringify(record, null, 2)}\n`, { flag: "wx" });
    await rename(pending, path.join(directory, "pages.json"));
  } finally {
    await rm(pending, { force: true });
  }
}
