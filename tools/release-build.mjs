// biome-ignore-all lint/suspicious/noUndeclaredEnvVars: The release build reads explicit release inputs.
/**
 * Release build of the site (`pnpm build:release`). It builds the simulator, the
 * content packs and the site in a separate work folder, so the development files in
 * apps/web/public and apps/web/dist stay unchanged. Then it writes `release.json`,
 * which the API and worker read to check that the site, the packs and the programs
 * are from one release (crates/common/src/config/release.rs).
 *
 *   node tools/release-build.mjs [--target prod|staging] [--work DIR]
 *
 * Output: <work>/dist. Run `node tools/release-check.mjs --dist <work>/dist` next.
 *
 * With PUBLIC_CHALLENGES=on it also writes the checked challenge page release
 * (<packs>/challenge-release.json) from the dated record packages/content/challenge-versions.json.
 * After a content change, date the new packs and commit the record (docs/release.md):
 *
 *   node tools/release-build.mjs --date-challenges [--packs DIR]
 *   node tools/release-build.mjs --check-challenges [--packs DIR]   (exit 1 when stale)
 */
import { execFileSync, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { checkSimModules } from "../packages/sim/wasm-modules.mjs";

const ROOT = fileURLToPath(new URL("../", import.meta.url));

/** Release hosts. PUBLIC_SITE_URL, PUBLIC_API_URL and PUBLIC_CDN_URL can replace them. */
export const TARGETS = Object.freeze({
  prod: {
    site: "https://cogore.com",
    api: "https://api.cogore.com",
    cdn: "https://cdn.cogore.com",
  },
  staging: {
    site: "https://staging.cogore.com",
    api: "https://staging-api.cogore.com",
    cdn: "https://cdn.cogore.com",
  },
});

const LOCAL_HOST = /^(?:localhost|.*\.localhost|127(?:\.\d{1,3}){3}|0\.0\.0\.0|\[::1?\]|::1?)$/i;

/** A public HTTPS origin with no path, user, query or fragment. */
export function releaseOrigin(name, value) {
  let url;
  try {
    url = new URL(value);
  } catch {
    throw new Error(`${name} must be an HTTPS URL.`);
  }
  if (
    url.protocol !== "https:" ||
    url.username ||
    url.password ||
    url.search ||
    url.hash ||
    url.pathname !== "/" ||
    LOCAL_HOST.test(url.hostname) ||
    /^\d+(?:\.\d+){3}$/.test(url.hostname)
  )
    throw new Error(`${name} must be a public HTTPS origin without a path: ${value}`);
  return url.origin;
}

function onOff(name, value, fallback) {
  // CI passes an unset repository variable as an empty string.
  const selected = value || fallback;
  if (selected !== "on" && selected !== "off") throw new Error(`${name} must be on or off.`);
  return selected;
}

/** A real calendar date in UTC, YYYY-MM-DD. */
export function releaseDate(value, now = new Date()) {
  const day = value ?? now.toISOString().slice(0, 10);
  const parsed = new Date(`${day}T00:00:00Z`);
  if (!/^\d{4}-\d{2}-\d{2}$/.test(day) || Number.isNaN(parsed.getTime()))
    throw new Error("COGORE_RELEASE_DATE must be a date, YYYY-MM-DD.");
  if (parsed.toISOString().slice(0, 10) !== day)
    throw new Error("COGORE_RELEASE_DATE must be a real date.");
  return day;
}

function gitRevision(root) {
  return execFileSync("git", ["rev-parse", "HEAD"], { cwd: root, encoding: "utf8" }).trim();
}

/**
 * The checked build environment and the release record. It refuses development
 * switches instead of removing them, so a wrong CI setting is visible.
 */
export function releasePlan({
  env = process.env,
  target = "prod",
  root = ROOT,
  work,
  now = new Date(),
  revision = () => gitRevision(root),
} = {}) {
  const hosts = TARGETS[target];
  if (!hosts) throw new Error(`Unknown release target: ${target}. Use prod or staging.`);
  if (env.PUBLIC_AUTH_TEST_MODE !== undefined)
    throw new Error("Unset PUBLIC_AUTH_TEST_MODE. A release build never has the test sign-in.");
  if (env.COGORE_CHALLENGE_MODE !== undefined && env.COGORE_CHALLENGE_MODE !== "production")
    throw new Error("Unset COGORE_CHALLENGE_MODE. A release build uses checked challenge pages.");
  const site = releaseOrigin("PUBLIC_SITE_URL", env.PUBLIC_SITE_URL || hosts.site);
  const api = releaseOrigin("PUBLIC_API_URL", env.PUBLIC_API_URL || hosts.api);
  const cdn = releaseOrigin("PUBLIC_CDN_URL", env.PUBLIC_CDN_URL || hosts.cdn);
  const accounts = onOff("PUBLIC_ACCOUNTS", env.PUBLIC_ACCOUNTS, "off");
  const challenges = onOff("PUBLIC_CHALLENGES", env.PUBLIC_CHALLENGES, "off");
  const turnstile = env.PUBLIC_TURNSTILE_SITE_KEY ?? "";
  if (accounts === "on") {
    if (!/^0x[0-9A-Za-z_-]{10,}$/.test(turnstile))
      throw new Error(
        "PUBLIC_ACCOUNTS=on needs the production PUBLIC_TURNSTILE_SITE_KEY (0x...). Test keys are refused.",
      );
  }
  if (env.PUBLIC_SOURCE_URL) {
    const source = new URL(env.PUBLIC_SOURCE_URL);
    if (source.protocol !== "https:" || LOCAL_HOST.test(source.hostname))
      throw new Error("PUBLIC_SOURCE_URL must be a public HTTPS URL.");
  }
  const sha = (env.COGORE_GIT_SHA || revision()).toLowerCase();
  if (!/^[0-9a-f]{40}$/.test(sha)) throw new Error("The release needs the full Git revision.");
  const day = releaseDate(env.COGORE_RELEASE_DATE || undefined, now);
  const version = JSON.parse(readFileSync(path.join(root, "package.json"), "utf8")).version;
  const cargo = readFileSync(path.join(root, "Cargo.toml"), "utf8").match(
    /\[workspace\.package\][^[]*?\nversion\s*=\s*"([^"]+)"/,
  )?.[1];
  if (version !== cargo)
    throw new Error(`package.json ${version} and Cargo.toml ${cargo} must have one version.`);
  work = path.resolve(root, work ?? path.join(".local/release-build", target));
  const folders = {
    work,
    public: path.join(work, "public"),
    packs: path.join(work, "public/packs"),
    wasm: path.join(work, "wasm"),
    dist: path.join(work, "dist"),
  };
  const buildEnv = { ...env };
  delete buildEnv.PUBLIC_AUTH_TEST_MODE;
  delete buildEnv.COGORE_CHALLENGE_MODE;
  Object.assign(buildEnv, {
    COGORE_RELEASE_BUILD: "1",
    COGORE_RELEASE_DATE: day,
    COGORE_GIT_SHA: sha,
    PUBLIC_API_URL: api,
    PUBLIC_ACCOUNTS: accounts,
    PUBLIC_CHALLENGES: challenges,
    PUBLIC_TURNSTILE_SITE_KEY: turnstile,
    COGORE_PATH_CONTENT_BASE_URL: `${site}/packs/`,
    COGORE_WEB_PUBLIC_DIR: folders.public,
    COGORE_CONTENT_PACKS_DIR: folders.packs,
    COGORE_WEB_OUT_DIR: folders.dist,
    COGORE_WASM_OUTPUT: folders.wasm,
    COGORE_WASM_DIR: folders.wasm,
  });
  const release = {
    schema: 1,
    version,
    revision: sha,
    contentVersion: null,
    siteUrl: site,
    apiUrl: api,
    cdnUrl: cdn,
    environment: target,
    releaseDate: day,
    accounts: accounts === "on",
    challenges: challenges === "on",
    partialContent: true,
  };
  return { buildEnv, release, folders };
}

/** Copies the tracked files of apps/web/public. Generated folders are built again. */
function stagePublic(root, destination) {
  const files = execFileSync("git", ["ls-files", "-z", "apps/web/public"], {
    cwd: root,
    encoding: "utf8",
  })
    .split("\0")
    .filter(Boolean);
  if (!files.includes("apps/web/public/_headers"))
    throw new Error("apps/web/public/_headers is not tracked.");
  for (const file of files) {
    const target = path.join(destination, path.relative("apps/web/public", file));
    mkdirSync(path.dirname(target), { recursive: true });
    copyFileSync(path.join(root, file), target);
  }
}

/** The dated source record of the challenge pages. Commit it with the content it dates. */
export const CHALLENGE_DATED_SOURCE = "packages/content/challenge-versions.json";
const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
const readJson = (file) => JSON.parse(readFileSync(file, "utf8"));

/**
 * The dated record for the challenge pages of a built pack folder. English lists every
 * challenge that has English text. Another locale lists a challenge only when its page QA
 * proof (`challenge:ID`) and the catalog proof (`challenge-index`) are in
 * packages/content/text/LOCALE/_qa.json; the Rust page release checks each proof. The date
 * of the previous record stays when nothing else changed. Changed content gets `date`
 * (default: today in UTC), so the date is the real date of the content.
 */
export function challengeDatedSource({ root = ROOT, packs, previous, date, now = new Date() }) {
  const manifest = readJson(path.join(packs, "manifest.json"));
  const core = readJson(path.join(packs, manifest.core.path));
  const locales = {};
  const names = Object.keys(manifest.locales).sort((a, b) =>
    a === "en" ? -1 : b === "en" ? 1 : a.localeCompare(b),
  );
  for (const locale of names) {
    const asset = manifest.locales[locale];
    const text = readJson(path.join(packs, asset.path));
    let ids = Object.keys(core.challenges)
      .filter((id) => text.challenges?.[id])
      .sort();
    if (locale !== "en") {
      const file = path.join(root, "packages/content/text", locale, "_qa.json");
      const proofs = existsSync(file) ? readJson(file) : {};
      ids = proofs["challenge-index"]
        ? ids.filter((id) => proofs[`challenge:${id}`] && locales.en?.challenges.includes(id))
        : [];
    }
    if (!ids.length) continue;
    locales[locale] = {
      localeSha256: asset.sha256,
      uiSha256: sha256(readFileSync(path.join(root, "packages/i18n/messages", `${locale}.json`))),
      challenges: ids,
    };
  }
  if (!locales.en) throw new Error("The packs have no English challenge text.");
  const record = {
    schema: 1,
    contentVersion: manifest.contentVersion,
    lastModified: "",
    coreSha256: manifest.core.sha256,
    metadataSha256: sha256(readFileSync(path.join(root, "apps/web/src/lib/challenge-pages.json"))),
    locales,
  };
  const same =
    previous && JSON.stringify({ ...previous, lastModified: "" }) === JSON.stringify(record);
  record.lastModified = same ? previous.lastModified : releaseDate(date, now);
  return record;
}

/** The fields of the dated record that differ from the current packs and sources. */
export function staleChallengeFields(recorded, current) {
  const fields = ["schema", "contentVersion", "coreSha256", "metadataSha256"].filter(
    (field) => recorded?.[field] !== current[field],
  );
  const locales = new Set([
    ...Object.keys(recorded?.locales ?? {}),
    ...Object.keys(current.locales),
  ]);
  for (const locale of locales)
    if (JSON.stringify(recorded?.locales?.[locale]) !== JSON.stringify(current.locales[locale]))
      fields.push(`locales.${locale}`);
  if (!fields.length && recorded?.lastModified !== current.lastModified)
    fields.push("lastModified");
  return fields;
}

/**
 * Checks the committed dated record against the built packs, then lets the content tool
 * write <packs>/challenge-release.json. The site build verifies that file again with the
 * page verifier (tools/challenge-release-verifier.mjs). No model or network is used.
 */
function challengePageRelease(root, folders, env) {
  const file = path.join(root, CHALLENGE_DATED_SOURCE);
  const fix = `Build the packs (pnpm content:dev), run "node tools/release-build.mjs --date-challenges", check the record and commit it (docs/release.md).`;
  if (!existsSync(file))
    throw new Error(`PUBLIC_CHALLENGES=on needs ${CHALLENGE_DATED_SOURCE}. ${fix}`);
  const recorded = readJson(file);
  const current = challengeDatedSource({ root, packs: folders.packs, previous: recorded });
  const stale = staleChallengeFields(recorded, current);
  if (stale.length)
    throw new Error(
      `${CHALLENGE_DATED_SOURCE} does not match the built content (${stale.join(", ")}). ${fix}`,
    );
  const output = path.join(folders.packs, "challenge-release.json");
  const toolchain = env.COGORE_RUST_TOOLCHAIN ?? env.COGORE_TEST_TOOLCHAIN;
  step(
    "challenge page release",
    "cargo",
    [
      ...(toolchain ? [`+${toolchain}`] : []),
      "run",
      "--locked",
      ...(env.COGORE_CONTENT_RELEASE === "1" ? ["--release"] : []),
      "-p",
      "cogore-cli",
      "--",
      "content",
      "page-release",
      "--pack",
      folders.packs,
      "--dated-source",
      file,
      "--output",
      output,
    ],
    { cwd: root, env },
  );
  const written = readJson(output);
  for (const [locale, { pageIds }] of Object.entries(written.locales))
    console.log(`[release-build] challenge pages ${locale}: ${pageIds.length - 1} and the catalog`);
}

function step(name, command, args, options) {
  console.log(`\n[release-build] ${name}`);
  const result = spawnSync(command, args, { stdio: "inherit", ...options });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(`${name} failed with exit code ${result.status}.`);
}

export function buildRelease(options = {}) {
  const root = options.root ?? ROOT;
  const { buildEnv, release, folders } = releasePlan({ ...options, root });
  rmSync(folders.work, { recursive: true, force: true });
  mkdirSync(folders.public, { recursive: true });
  mkdirSync(folders.wasm, { recursive: true });
  stagePublic(root, folders.public);
  const run = { cwd: root, env: buildEnv };
  step("simulator", process.execPath, ["packages/sim/build.mjs"], run);
  // The site build takes every module from this folder. A missing module would ship a
  // site whose lab or extended levels cannot run, so stop with the missing files.
  checkSimModules(folders.wasm);
  step("content packs", process.execPath, ["tools/path-content-dev.mjs"], run);
  if (release.challenges) challengePageRelease(root, folders, buildEnv);
  step("training model", process.execPath, ["tools/train-build.mjs"], run);
  step("site", "pnpm", ["--filter", "@cogore/web", "build"], run);
  const manifest = JSON.parse(readFileSync(path.join(folders.dist, "packs/manifest.json"), "utf8"));
  if (typeof manifest.contentVersion !== "string" || !manifest.contentVersion)
    throw new Error("The built packs have no content version.");
  release.contentVersion = manifest.contentVersion;
  // The content CLI writes only partial packs today ("dev-" names). A complete
  // release pack has another name, and release-check refuses partial content for prod.
  release.partialContent = /^dev-/.test(manifest.contentVersion);
  writeFileSync(path.join(folders.dist, "release.json"), `${JSON.stringify(release, null, 2)}\n`);
  console.log(
    `\n[release-build] ${release.environment} ${release.version} ${release.revision.slice(0, 12)} content ${release.contentVersion}`,
  );
  console.log(`[release-build] Next: node tools/release-check.mjs --dist ${folders.dist}`);
  return { release, dist: folders.dist };
}

/** The fields of the committed dated record that differ from built packs (empty: current). */
export function checkChallengeDates({ root = ROOT, packs = "apps/web/public/packs" } = {}) {
  const file = path.join(root, CHALLENGE_DATED_SOURCE);
  const recorded = existsSync(file) ? readJson(file) : undefined;
  const current = challengeDatedSource({
    root,
    packs: path.resolve(root, packs),
    previous: recorded,
  });
  return staleChallengeFields(recorded, current);
}

/** Writes the dated record for built packs (default: the development packs of pnpm content:dev). */
export function dateChallenges({ root = ROOT, packs = "apps/web/public/packs", date } = {}) {
  const file = path.join(root, CHALLENGE_DATED_SOURCE);
  const previous = existsSync(file) ? readJson(file) : undefined;
  const record = challengeDatedSource({ root, packs: path.resolve(root, packs), previous, date });
  writeFileSync(file, `${JSON.stringify(record, null, 2)}\n`);
  const counts = Object.entries(record.locales)
    .map(([locale, value]) => `${locale} ${value.challenges.length}`)
    .join(", ");
  console.log(
    `[release-build] ${CHALLENGE_DATED_SOURCE}: ${record.contentVersion}, ${record.lastModified}, challenges ${counts}`,
  );
  return record;
}

function parseArguments(argv) {
  const options = {};
  for (let index = 0; index < argv.length; index += 1) {
    const [flag, inline] = argv[index].split("=", 2);
    const value = () => inline ?? argv[++index];
    if (flag === "--target") options.target = value();
    else if (flag === "--work") options.work = value();
    else if (flag === "--date-challenges") options.dateChallenges = true;
    else if (flag === "--check-challenges") options.checkChallenges = true;
    else if (flag === "--packs") options.packs = value();
    else throw new Error(`Unknown option: ${argv[index]}`);
  }
  return options;
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  try {
    const {
      dateChallenges: dating,
      checkChallenges: checking,
      packs,
      ...options
    } = parseArguments(process.argv.slice(2));
    if (dating) dateChallenges({ packs });
    else if (checking) {
      const stale = checkChallengeDates({ packs });
      if (stale.length)
        throw new Error(
          `${CHALLENGE_DATED_SOURCE} does not match the packs (${stale.join(", ")}). Run node tools/release-build.mjs --date-challenges and commit the record.`,
        );
      console.log(`[release-build] ${CHALLENGE_DATED_SOURCE} matches the packs.`);
    } else if (packs) throw new Error("--packs needs --date-challenges or --check-challenges.");
    else buildRelease(options);
  } catch (error) {
    console.error(`[release-build] ${error.message}`);
    process.exitCode = 1;
  }
}
