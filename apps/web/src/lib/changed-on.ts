import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

/** The day of the newest commit of each file, `YYYY-MM-DD` in UTC. Undefined: not known. */
let days: ReadonlyMap<string, string> | undefined;

/** Reads `git log --name-only`: a day line that starts with a NUL, then the files of a commit. */
export function commitDays(log: string): Map<string, string> {
  const found = new Map<string, string>();
  let day = "";
  for (const line of log.split("\n")) {
    if (line.startsWith("\0")) day = line.slice(1);
    // The log starts with the newest commit, so the first day of a file is its newest one.
    else if (line && !found.has(line)) found.set(line, day);
  }
  return found;
}

function read(): ReadonlyMap<string, string> {
  const git = (...args: string[]) =>
    execFileSync("git", ["-c", "core.quotepath=off", ...args], {
      cwd: fileURLToPath(new URL(".", import.meta.url)),
      encoding: "utf8",
      env: { ...process.env, TZ: "UTC" },
      maxBuffer: 64 * 1024 * 1024,
      stdio: ["ignore", "pipe", "ignore"],
    });
  try {
    // A shallow clone gives each file the day of its one commit, which is false.
    if (git("rev-parse", "--is-shallow-repository").trim() !== "false") return new Map();
    return commitDays(
      git(
        "log",
        "--date=format-local:%Y-%m-%d",
        "--format=%x00%cd",
        "--name-only",
        "--",
        ":/packages/content",
        ":/apps/web/src/features/labs",
        ":/apps/web/src/features/tools",
      ),
    );
  } catch {
    // An archive of the source has no Git history. The sitemap then has no dates.
    return new Map();
  }
}

/**
 * Build only. The day a page changed, for the sitemap: the newest commit of its source files.
 * Name files from the repository root. A name that ends with `/` stands for a folder.
 */
export function changedOn(...sources: readonly string[]): { lastModified?: string } {
  days ??= read();
  let newest = "";
  for (const source of sources) {
    if (!source.endsWith("/")) {
      const day = days.get(source) ?? "";
      if (day > newest) newest = day;
      continue;
    }
    for (const [file, day] of days) if (file.startsWith(source) && day > newest) newest = day;
  }
  return newest ? { lastModified: newest } : {};
}
