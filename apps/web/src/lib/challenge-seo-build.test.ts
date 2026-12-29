import { createHash } from "node:crypto";
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, resolve } from "node:path";
import type { BuiltChallenge } from "@cogore/schema";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ChallengePageData } from "./challenge-seo";
import { loadChallengeScope, publishedWorldLabels } from "./challenge-seo-build";

const hash = (bytes: Buffer) => createHash("sha256").update(bytes).digest("hex");
const roots: string[] = [];
afterEach(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});
function fixture() {
  const repository = mkdtempSync(resolve(tmpdir(), "cogore-page-release-"));
  roots.push(repository);
  const pack = resolve(repository, "pack");
  // The reader opens the manifest, core and locale packs only; the Path packs are large.
  const packs = resolve("apps/web/public/packs");
  cpSync(packs, pack, {
    recursive: true,
    filter: (source) => source !== resolve(packs, "path"),
  });
  for (const file of ["apps/web/src/lib/challenge-pages.json", "packages/i18n/messages/en.json"]) {
    mkdirSync(dirname(resolve(repository, file)), { recursive: true });
    cpSync(resolve(file), resolve(repository, file));
  }
  const manifest = JSON.parse(readFileSync(resolve(pack, "manifest.json"), "utf8"));
  const ids = ["challenge-index", "challenge:work-queue"];
  const release = {
    schema: 1,
    contentVersion: manifest.contentVersion,
    lastModified: "2026-10-04",
    core: manifest.core,
    metadataSha256: hash(
      readFileSync(resolve(repository, "apps/web/src/lib/challenge-pages.json")),
    ),
    locales: {
      en: {
        asset: manifest.locales.en,
        uiSha256: hash(readFileSync(resolve(repository, "packages/i18n/messages/en.json"))),
        pageIds: ids,
        pageHashes: Object.fromEntries(ids.map((id) => [id, "a".repeat(64)])),
        qaHashes: {},
      },
    },
  };
  const input = resolve(pack, "challenge-release.json");
  const save = () => writeFileSync(input, JSON.stringify(release));
  save();
  const verify = vi.fn(); // Native proof semantics have separate Rust tests.
  const options = { repository, pack, input, verify };
  return { repository, pack, release, input, save, verify, options };
}

// Each case copies and parses the full development core pack (about 6 MB); under load
// that takes more than the 5 s default.
describe("checked challenge release reader", { timeout: 30_000 }, () => {
  it("requires an explicit development mode and fails closed by default", () => {
    expect(loadChallengeScope({ mode: "development", input: "/absent" })).toEqual({
      mode: "development",
    });
    expect(() => loadChallengeScope({ input: "/absent" })).toThrow();
    expect(() => loadChallengeScope({ mode: "preview", input: "/absent" })).toThrow(/Unknown/);
  });
  it("uses native verification and exact approved page IDs", () => {
    const f = fixture();
    expect(loadChallengeScope(f.options)).toEqual({
      mode: "published",
      contentVersion: f.release.contentVersion,
      lastModified: "2026-10-04",
      pages: { en: ["challenge-index", "challenge:work-queue"] },
    });
    expect(f.verify).toHaveBeenCalledOnce();
    f.verify.mockImplementation(() => {
      throw Error("Current QA proof is absent");
    });
    expect(() => loadChallengeScope(f.options)).toThrow(/proof/);
  });
  it("rejects stale UI, metadata, assets, false dates and duplicate or unknown page IDs", () => {
    for (const field of ["ui", "metadata", "asset", "date", "unknown", "duplicate", "hash"]) {
      const f = fixture();
      if (field === "ui") f.release.locales.en.uiSha256 = "b".repeat(64);
      if (field === "metadata") f.release.metadataSha256 = "b".repeat(64);
      if (field === "asset") f.release.locales.en.asset.sha256 = "b".repeat(64);
      if (field === "date") f.release.lastModified = "2026-02-30";
      if (field === "unknown") f.release.locales.en.pageIds.push("challenge:absent");
      if (field === "duplicate") f.release.locales.en.pageIds.push("challenge:work-queue");
      if (field === "hash") f.release.locales.en.pageHashes["challenge-index"] = "invalid";
      f.save();
      expect(() => loadChallengeScope(f.options), field).toThrow();
    }
  });
  it("rejects a release input changed while the native check runs", () => {
    const f = fixture();
    f.verify.mockImplementation(() => {
      f.release.lastModified = "2026-10-03";
      f.save();
    });
    expect(() => loadChallengeScope(f.options)).toThrow(/changed/);
  });
});

describe("published world labels", () => {
  it("uses exact catalog values and rejects a missing label for any selected world", () => {
    const challenge = {
      spec: { stages: [{ level: { world: "queue" } }, { level: { world: "wire" } }] },
    } as unknown as BuiltChallenge;
    const data: ChallengePageData = {
      contentVersion: "local-fixture",
      challenges: [
        {
          challenge,
          words: JSON.parse(
            readFileSync(resolve("packages/content/text/en/challenges/work-queue.json"), "utf8"),
          ),
        },
      ],
    };
    const messages = { "challenge.world": "Monde", "world.queue": "File", "world.wire": "Liaison" };
    expect(publishedWorldLabels(data, messages)).toEqual({
      worldLabel: "Monde",
      worldNames: { queue: "File", wire: "Liaison" },
    });
    for (const key of Object.keys(messages)) {
      const incomplete: Record<string, string> = { ...messages };
      delete incomplete[key];
      expect(() => publishedWorldLabels(data, incomplete)).toThrow(/missing/);
    }
  });
});
