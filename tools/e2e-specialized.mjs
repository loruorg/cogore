import { readFile, stat } from "node:fs/promises";
import path from "node:path";
import { workQueueV2ContentFiles } from "../tests/e2e/work-queue-v2-account.mjs";
import { checkE2EOrigins } from "./e2e-origins.mjs";

export const specializedQueueSpecs = [
  "work-queue-v2.spec.ts",
  "work-queue-v2-account.spec.ts",
  "work-queue-history.spec.ts",
];
const services = [
  "TEST_DATABASE_URL",
  "TEST_REDIS_URL",
  "TEST_SMTP_HOST",
  "TEST_SMTP_PORT",
  "TEST_MAILPIT_URL",
];
const locales = ["en", "fr", "de", "zh", "ja", "es", "pt", "ko", "it", "ru", "tr"];
const localHost = (host) => ["localhost", "127.0.0.1", "[::1]", "::1"].includes(host);
const absolute = (value, name) => {
  if (typeof value !== "string" || !path.isAbsolute(value))
    throw Error(`Missing absolute queue input: ${name}`);
};
const hash = (value, name) => {
  if (typeof value !== "string" || !/^[a-f0-9]{64}$/u.test(value))
    throw Error(`Missing queue input hash: ${name}`);
};
const localUrl = (value, protocols, name) => {
  const url = new URL(value);
  if (!protocols.includes(url.protocol) || !localHost(url.hostname))
    throw Error(`${name} must use a local service.`);
};

export function queueGateSelection(options, { grouped = false } = {}) {
  const v2 = options.includes("--work-queue-v2"),
    history = options.includes("--work-queue-history");
  const focused = v2 || history;
  if (focused && options.includes("--accounts-only"))
    throw Error("Queue flags cannot be combined with --accounts-only.");
  if (focused && options.some((value) => value.startsWith("--config=")))
    throw Error("Queue controllers use their own fixed test configuration.");
  const all = !grouped && !focused && !options.includes("--accounts-only");
  return {
    focused,
    v2: v2 || all,
    history: history || all,
  };
}

/** This checks complete input metadata before builds. Each controller then verifies all fixed bytes. */
export async function queueGatePreflight(selection, env) {
  if (!selection.v2 && !selection.history) return;
  for (const key of services)
    if (!env[key]) throw Error(`Missing owned queue runner input: ${key}`);
  localUrl(env.TEST_DATABASE_URL, ["postgres:", "postgresql:"], "TEST_DATABASE_URL");
  localUrl(env.TEST_REDIS_URL, ["redis:"], "TEST_REDIS_URL");
  localUrl(env.TEST_MAILPIT_URL, ["http:"], "TEST_MAILPIT_URL");
  if (
    !localHost(env.TEST_SMTP_HOST) ||
    !/^[0-9]+$/u.test(env.TEST_SMTP_PORT) ||
    Number(env.TEST_SMTP_PORT) < 1 ||
    Number(env.TEST_SMTP_PORT) > 65535
  )
    throw Error("Queue SMTP must use a local host and valid port.");
  if (selection.focused && selection.v2) absolute(env.TEST_API_BINARY, "TEST_API_BINARY");
  for (const [selected, key, model] of [
    [selection.v2, "WORK_QUEUE_V2_RUN_INPUTS", "v2"],
    [selection.history, "WORK_QUEUE_HISTORY_RUN_INPUTS", "history"],
  ]) {
    if (!selected) continue;
    absolute(env[key], key);
    if ((await stat(env[key])).size > 65536) throw Error(`${key} exceeds its byte bound.`);
    const data = JSON.parse(await readFile(env[key], "utf8"));
    if (!data || Array.isArray(data) || data.schema !== 1)
      throw Error(`${key} has an invalid schema.`);
    const origins = checkE2EOrigins(data.origins, env);
    if (model === "v2") {
      for (const field of [
        "manifest",
        "faultManifest",
        "historyManifest",
        "baselineDist",
        "faultDist",
        "contentDirectory",
      ])
        absolute(data[field], field);
      for (const field of ["manifest", "faultManifest", "historyManifest"])
        hash(data[`${field}Sha256`], field);
      const files = workQueueV2ContentFiles;
      if (!data.contentFiles || Object.keys(data.contentFiles).length !== files.length)
        throw Error("V2 runner metadata must pin all content files.");
      for (const file of files) hash(data.contentFiles[file], file);
    } else {
      for (const field of [
        "archiveDirectory",
        "registryFile",
        "v1MessagesFile",
        "historyMessagesDirectory",
      ])
        absolute(data[field], field);
      for (const field of ["archiveDescriptorSha256", "registrySha256", "v1MessagesSha256"])
        hash(data[field], field);
      for (const locale of locales) hash(data.historyMessagesSha256?.[locale], locale);
      localUrl(data.siteUrl, ["http:"], "history siteUrl");
      localUrl(data.apiUrl, ["http:"], "history apiUrl");
      if (data.siteUrl !== origins.primary || data.apiUrl !== origins.api)
        throw Error("History hosts differ from the saved E2E origins.");
      for (const name of ["v1", "v2", "empty", "replacement"]) {
        const mode = data.modes?.[name];
        if (!mode) throw Error(`Missing history mode: ${name}`);
        absolute(mode.shell, `${name}.shell`);
        hash(mode.shellSha256, `${name}.shell`);
        if (name !== "v1") {
          absolute(mode.registryFile, `${name}.registryFile`);
          hash(mode.registrySha256, `${name}.registry`);
        }
        if (name === "v1" || name === "v2")
          for (const field of ["binary", "manifest"]) {
            absolute(mode[field], `${name}.${field}`);
            hash(mode[`${field}Sha256`], `${name}.${field}`);
          }
      }
    }
  }
}
